//! Runs the requested tests against a server and prints the results.

use std::io::{self, Write};
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

use crate::cli::{ClientOptions, OutputFormat};
use crate::connection::{Control, POLL_INTERVAL, prepare, read_message, send_message};
use crate::error::{Error, Result};
use crate::flow::Side;
use crate::latency::Pinger;
use crate::progress::Interval;
use crate::protocol::{self, Join, Message, RESPONSE_LENGTH, Response};
use crate::report::{self, TestReport};
use crate::session::{self, Media};
use crate::settings::{TestSettings, Transport, UdpSettings};
use crate::tcp::DataStream;
use crate::udp::{UdpChannel, connect_client_socket};

const CONNECT_LIMIT: Duration = Duration::from_secs(5);
const HANDSHAKE_LIMIT: Duration = Duration::from_secs(10);
/// Longer than the server waits, so that normally the server decides and both sides report
/// the same reason.
const START_LIMIT: Duration = Duration::from_secs(10);

pub fn run(options: &ClientOptions, output: &mut dyn Write) -> Result<()> {
    match options.output {
        OutputFormat::Text => run_tests(options, output).map(|_| ()),
        OutputFormat::Json => run_for_json(options, output),
    }
}

fn run_for_json(options: &ClientOptions, output: &mut dyn Write) -> Result<()> {
    let outcome = run_tests(options, &mut io::sink());
    let document = match &outcome {
        Ok(reports) => report::success(reports),
        Err(error) => report::failure(&error.to_string()),
    };
    print_line(output, &document.to_string())?;
    outcome.map(|_| ())
}

fn run_tests(options: &ClientOptions, output: &mut dyn Write) -> Result<Vec<TestReport>> {
    let tests = options.direction.tests().iter();
    tests.map(|&traffic| run_test(options, options.settings(traffic), output)).collect()
}

fn run_test(options: &ClientOptions, settings: TestSettings, output: &mut dyn Write) -> Result<TestReport> {
    let stream = connect(&options.host, options.port)?;
    let server = stream.peer_addr()?;
    let token = shake_hands(&stream, &settings)?;
    print_line(output, &report::heading(&settings, server))?;

    let mut control = Control::new(stream)?;
    let mut pinger = Pinger::default();
    pinger.measure_idle(&mut control)?;
    control.send(&Message::Prepare)?;
    let media = open_media(&mut control, &settings, token, &mut pinger)?;

    let mut intervals = Vec::new();
    let mut on_interval = |interval: Interval| {
        print_line(output, &report::interval_line(&settings, &interval))?;
        intervals.push(interval);
        Ok(())
    };
    let results = session::run(&mut control, &settings, Side::Client, &media, &mut pinger, &mut on_interval)?;
    let report = TestReport {
        settings,
        server,
        intervals,
        idle_latency: pinger.idle(),
        loaded_latency: pinger.loaded(),
        results,
    };
    report::summary(&report).iter().try_for_each(|line| print_line(output, line))?;
    Ok(report)
}

fn connect(host: &str, port: u16) -> Result<TcpStream> {
    let addresses =
        (host, port).to_socket_addrs().map_err(|source| Error::Resolve { host: host.to_owned(), source })?;
    let mut last_failure = io::Error::new(io::ErrorKind::NotFound, "the host has no address");
    for address in addresses {
        match connect_address(&address) {
            Ok(stream) => return Ok(stream),
            Err(error) => last_failure = error,
        }
    }
    Err(Error::Connect { host: host.to_owned(), source: last_failure })
}

fn connect_address(address: &SocketAddr) -> io::Result<TcpStream> {
    let stream = TcpStream::connect_timeout(address, CONNECT_LIMIT)?;
    prepare(&stream)?;
    Ok(stream)
}

fn shake_hands(stream: &TcpStream, settings: &TestSettings) -> Result<u64> {
    send_message(stream, &protocol::encode_request(settings))?;
    let deadline = Instant::now() + HANDSHAKE_LIMIT;
    let message: [u8; RESPONSE_LENGTH] =
        read_message(stream, deadline, "waiting for the server's handshake")?;
    match protocol::decode_response(&message)? {
        Response::Accepted { token } => Ok(token),
        Response::Rejected(rejection) => Err(Error::Rejected(rejection)),
    }
}

/// Opens what carries the test data and returns once the server has started the test.
fn open_media(
    control: &mut Control,
    settings: &TestSettings,
    token: u64,
    pinger: &mut Pinger,
) -> Result<Media> {
    match settings.transport {
        Transport::Tcp => {
            let streams = open_streams(control, settings, token)?;
            let timeout = Error::Timeout("waiting for the server to start the test");
            await_start(control, pinger, || Ok(()), timeout)?;
            Ok(Media::Tcp(streams))
        }
        Transport::Udp(udp) => open_udp(control, udp, token, pinger).map(Media::Udp),
    }
}

fn open_streams(control: &Control, settings: &TestSettings, token: u64) -> Result<Vec<DataStream>> {
    let server = control.stream().peer_addr()?;
    let mut streams = Vec::new();
    for &direction in settings.traffic.directions() {
        for index in 0..settings.parallel {
            let stream = connect_address(&server)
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
    token: u64,
    pinger: &mut Pinger,
) -> Result<UdpChannel> {
    let socket = connect_client_socket(control.stream())?;
    let channel = UdpChannel { socket, token, settings };
    let timeout = Error::Timeout("reaching the server over UDP (is a firewall blocking the port?)");
    await_start(control, pinger, || channel.send_hello(), timeout)?;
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
                Some(Message::Pong(id)) => pinger.record_pong(id, Instant::now())?,
                Some(_) => return Err(Error::InvalidMessage("not expected before the test starts")),
                None => {}
            }
        }
    }
    Err(timeout)
}

fn print_line(output: &mut dyn Write, line: &str) -> Result<()> {
    writeln!(output, "{line}").map_err(Error::Output)
}
