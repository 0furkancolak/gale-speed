//! Runs the requested tests against a server and prints the results.

use std::io::{self, Write};
use std::time::{Duration, Instant};

use crate::assessment::Assessment;
use crate::cli::{ClientOptions, OutputFormat, Storage, Target, TestPlan};
use crate::connection::{Control, POLL_INTERVAL, send_message};
use crate::display::{Display, Event, Lines, Silence, print_line, print_lines};
use crate::error::{Error, Result};
use crate::flow::Side;
use crate::key::Key;
use crate::latency::Pinger;
use crate::progress::Progress;
use crate::protocol::{self, Join, Message, Purpose};
use crate::report::{self, TestReport};
use crate::screen;
use crate::session::{self, Media};
use crate::settings::{TestSettings, Transport, UdpSettings};
use crate::storage;
use crate::tcp::DataStream;
use crate::udp::{Ends, UdpChannel, connect_client_socket};
pub use checks::{path_mtu, ping};
use connect::{Admitted, connect_address};

mod checks;
mod connect;

/// Longer than the server waits, so that normally the server decides and both sides report
/// the same reason.
const START_LIMIT: Duration = Duration::from_secs(10);

pub fn run(options: &ClientOptions, output: &mut dyn Write) -> Result<()> {
    match options.output {
        OutputFormat::Automatic if screen::is_available() => run_on_screen(options, output),
        OutputFormat::Automatic | OutputFormat::Lines => run_with_lines(options, output),
        OutputFormat::Json => run_for_json(options, output),
    }
}

fn run_with_lines(options: &ClientOptions, output: &mut dyn Write) -> Result<()> {
    let reports = run_tests(&options.target, &options.plan, &mut Lines::new(output))?;
    conclude(options, &reports, output)
}

/// The screen vanishes at the end, so the results are printed after it.
fn run_on_screen(options: &ClientOptions, output: &mut dyn Write) -> Result<()> {
    let (target, plan) = (options.target.clone(), options.plan.clone());
    let reports = screen::run(move |display| run_tests(&target, &plan, display))?;
    for report in &reports {
        print_line(output, &report::heading(&report.settings, report.server))?;
        print_lines(output, &report::summary(report))?;
    }
    conclude(options, &reports, output)
}

fn conclude(options: &ClientOptions, reports: &[TestReport], output: &mut dyn Write) -> Result<()> {
    let assessment = Assessment::of(reports);
    print_lines(output, &report::assessment_lines(assessment.as_ref()))?;
    if options.storage == Storage::Save {
        let path = storage::save(&report::success(reports, assessment.as_ref()))?;
        print_line(output, &format!("Saved as {}", path.display()))?;
    }
    Ok(())
}

fn run_for_json(options: &ClientOptions, output: &mut dyn Write) -> Result<()> {
    let outcome = run_tests(&options.target, &options.plan, &mut Silence);
    let document = match &outcome {
        Ok(reports) => report::success(reports, Assessment::of(reports).as_ref()),
        Err(error) => report::failure(&error.to_string()),
    };
    print_line(output, &document.to_string())?;
    if outcome.is_ok() && options.storage == Storage::Save {
        storage::save(&document)?;
    }
    outcome.map(|_| ())
}

pub fn load_key(target: &Target) -> Result<Option<Key>> {
    Key::load(target.key_file.as_deref()).map_err(Error::Key)
}

/// Runs all tests of the plan one after the other.
pub fn run_tests(target: &Target, plan: &TestPlan, display: &mut dyn Display) -> Result<Vec<TestReport>> {
    let key = load_key(target)?;
    let tests = plan.direction.tests().iter();
    tests.map(|&traffic| run_test(target, key.as_ref(), plan.settings(traffic), display)).collect()
}

fn run_test(
    target: &Target,
    key: Option<&Key>,
    settings: TestSettings,
    display: &mut dyn Display,
) -> Result<TestReport> {
    let on_queued = &mut |position| display.show(Event::Queued(position));
    let Admitted { stream, server, token } =
        connect::request(target, key, &Purpose::Test(settings), on_queued)?;
    display.show(Event::Started { settings, server })?;

    let mut control = Control::new(stream)?;
    let mut pinger = Pinger::default();
    pinger.measure_idle(&mut control)?;
    control.send(&Message::Prepare)?;
    let media = open_media(&mut control, &settings, token, &mut pinger)?;

    let mut intervals = Vec::new();
    let mut on_progress = |progress: Progress| {
        display.show(Event::Progress(&progress))?;
        if let Progress::Interval(interval) = progress {
            intervals.push(interval);
        }
        Ok(())
    };
    let results = session::run(&mut control, &settings, Side::Client, &media, &mut pinger, &mut on_progress)?;
    let report = TestReport {
        settings,
        server,
        intervals,
        idle_latency: pinger.idle(),
        loaded_latency: pinger.loaded(),
        results,
    };
    display.show(Event::Finished(&report))?;
    Ok(report)
}

/// Opens what carries the test data and returns once the server has started the test.
fn open_media(
    control: &mut Control,
    settings: &TestSettings,
    token: u64,
    pinger: &mut Pinger,
) -> Result<Media> {
    match settings.transport {
        Transport::Tcp(_) => {
            let streams = open_streams(control, settings, token)?;
            let timeout = Error::Timeout("waiting for the server to start the test");
            await_start(control, pinger, || Ok(()), timeout)?;
            Ok(Media::Tcp(streams))
        }
        Transport::Udp(udp) => open_udp(control, udp, settings.parallel, token, pinger).map(Media::Udp),
    }
}

fn open_streams(control: &Control, settings: &TestSettings, token: u64) -> Result<Vec<DataStream>> {
    let server = control.stream().peer_addr()?;
    let buffer_bytes = match settings.transport {
        Transport::Tcp(tcp) => tcp.buffer_bytes,
        Transport::Udp(_) => None,
    };
    let mut streams = Vec::new();
    for &direction in settings.traffic.directions() {
        for index in 0..settings.parallel {
            let stream = connect_address(&server, buffer_bytes)
                .map_err(|source| Error::Connect { host: server.to_string(), source })?;
            send_message(&stream, &protocol::encode_join(&Join { token, direction, index }))?;
            streams.push(DataStream { direction, index, stream });
        }
    }
    Ok(streams)
}

fn open_udp(
    control: &mut Control,
    settings: UdpSettings,
    parallel: u8,
    token: u64,
    pinger: &mut Pinger,
) -> Result<UdpChannel> {
    let sockets = (0..parallel).map(|_| connect_client_socket(control.stream()));
    let ends = Ends::Client(sockets.collect::<io::Result<_>>()?);
    let channel = UdpChannel { ends, token, settings, parallel };
    let timeout = Error::Timeout("reaching the server over UDP (is a firewall blocking the port?)");
    await_start(control, pinger, || channel.send_hellos(), timeout)?;
    Ok(channel)
}

/// Repeats `knock` until the server starts the test.
fn await_start(
    control: &mut Control,
    pinger: &mut Pinger,
    knock: impl Fn() -> Result<()>,
    timeout: Error,
) -> Result<()> {
    let deadline = Instant::now() + START_LIMIT;
    while Instant::now() < deadline {
        knock()?;
        let next_knock = Instant::now() + POLL_INTERVAL;
        while Instant::now() < next_knock {
            match control.poll()? {
                Some(Message::Start) => return Ok(()),
                // Answers to idle pings may still be on their way.
                Some(Message::Pong(id)) => {
                    pinger.record_pong(id, Instant::now())?;
                }
                Some(_) => return Err(Error::InvalidMessage("not expected before the test starts")),
                None => {}
            }
        }
    }
    Err(timeout)
}
