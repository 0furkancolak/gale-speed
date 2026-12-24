//! Accepts clients and runs one test at a time.

use std::io::{self, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use crate::cli::ServerOptions;
use crate::connection::{Control, prepare, read_message, send_message};
use crate::error::{Error, Result};
use crate::flow::Side;
use crate::format::{self, total_bytes};
use crate::latency::Pinger;
use crate::protocol::{self, AbortReason, Message, OPENING_LENGTH, Opening, Rejection, Response};
use crate::random::session_token;
use crate::session::{self, Media, Results};
use crate::settings::{TestSettings, Transport};
use crate::tcp::DataStream;
use crate::udp::{UdpChannel, bind_server_socket};
use joins::{Booking, JoinDesk, Joined};
use log::Log;
use slot::{SlotGuard, Slots};

mod joins;
mod log;
mod slot;
mod timestamp;

/// Leaves room for handshakes next to a test with 16 streams in both directions.
const MAX_CONNECTIONS: usize = 64;
const CONCURRENT_TESTS: usize = 1;
const HANDSHAKE_LIMIT: Duration = Duration::from_secs(5);
const IDLE_PHASE_LIMIT: Duration = Duration::from_secs(5);
/// Longer than a finished test needs to wind down, so back-to-back tests are not refused.
const TEST_SLOT_WAIT: Duration = Duration::from_secs(3);
const ACCEPT_RETRY_PAUSE: Duration = Duration::from_millis(100);

pub fn run(options: &ServerOptions, output: &mut dyn Write) -> Result<()> {
    let listener = TcpListener::bind((options.bind, options.port)).map_err(Error::Listen)?;
    let address = listener.local_addr().map_err(Error::Listen)?;
    writeln!(output, "Listening on {address}").map_err(Error::Output)?;
    let shared = Shared {
        connection_slots: Arc::new(Slots::new(MAX_CONNECTIONS)),
        test_slots: Arc::new(Slots::new(CONCURRENT_TESTS)),
        join_desk: Arc::default(),
        log: Log::start(io::stderr()).map_err(Error::Listen)?,
    };
    accept_forever(&listener, &shared)
}

/// What all connections share.
#[derive(Clone)]
struct Shared {
    connection_slots: Arc<Slots>,
    test_slots: Arc<Slots>,
    join_desk: Arc<JoinDesk>,
    log: Log,
}

fn accept_forever(listener: &TcpListener, shared: &Shared) -> ! {
    loop {
        match listener.accept() {
            Ok((stream, peer)) => spawn_handler(stream, peer, shared),
            Err(error) => {
                shared.log.write(format!("cannot accept a connection: {error}"));
                thread::sleep(ACCEPT_RETRY_PAUSE);
            }
        }
    }
}

fn spawn_handler(stream: TcpStream, peer: SocketAddr, shared: &Shared) {
    let Some(connection_slot) = Slots::acquire(&shared.connection_slots, Duration::ZERO) else {
        shared.log.write(format!("{peer}: dropped, too many connections"));
        return;
    };
    let handler_shared = shared.clone();
    let handler = move || match handle_connection(stream, connection_slot, &handler_shared) {
        Ok(Some(summary)) => handler_shared.log.write(format!("{peer}: {summary}")),
        Ok(None) => {}
        Err(error) => handler_shared.log.write(format!("{peer}: {error}")),
    };
    if let Err(error) = thread::Builder::new().spawn(handler) {
        shared.log.write(format!("{peer}: cannot start a thread: {error}"));
    }
}

/// Returns the summary of a test, or `None` for a stream that joined one.
fn handle_connection(stream: TcpStream, slot: SlotGuard, shared: &Shared) -> Result<Option<String>> {
    prepare(&stream)?;
    match read_opening(&stream)? {
        Opening::Join(join) => {
            let data = DataStream { direction: join.direction, index: join.index, stream };
            if shared.join_desk.deliver(join.token, Joined { data, slot }) {
                return Ok(None);
            }
            Err(Error::InvalidMessage("data stream without a test"))
        }
        Opening::Test(settings) => {
            let Some(_test_slot) = Slots::acquire(&shared.test_slots, TEST_SLOT_WAIT) else {
                return Err(reject(&stream, Rejection::Busy));
            };
            serve_test(stream, &settings, shared).map(Some)
        }
    }
}

fn read_opening(stream: &TcpStream) -> Result<Opening> {
    let deadline = Instant::now() + HANDSHAKE_LIMIT;
    let opening: [u8; OPENING_LENGTH] = read_message(stream, deadline, "waiting for the handshake")?;
    protocol::decode_opening(&opening).map_err(|rejection| reject(stream, rejection))
}

/// Tells the client why, and returns the error to log. A client that has already gone does
/// not change the reason.
fn reject(stream: &TcpStream, rejection: Rejection) -> Error {
    let response = protocol::encode_response(Response::Rejected(rejection));
    let _ = send_message(stream, &response);
    Error::Rejected(rejection)
}

fn serve_test(stream: TcpStream, settings: &TestSettings, shared: &Shared) -> Result<String> {
    let token = session_token();
    let udp_channel = match settings.transport {
        Transport::Tcp => None,
        Transport::Udp(udp) => {
            let socket =
                bind_server_socket(&stream).map_err(|_| reject(&stream, Rejection::UdpUnavailable))?;
            Some(UdpChannel { socket, token, settings: udp })
        }
    };
    let booking = JoinDesk::book(&shared.join_desk, token);
    send_message(&stream, &protocol::encode_response(Response::Accepted { token }))?;
    let mut control = Control::new(stream)?;
    let outcome = run_test(&mut control, settings, udp_channel, booking);
    match &outcome {
        Ok(_) => control.drain(),
        Err(Error::NoHello) => control.abort(AbortReason::UdpBlocked),
        Err(Error::Stalled | Error::Timeout(_)) => control.abort(AbortReason::Stalled),
        Err(_) => {}
    }
    outcome.map(|results| summarize(settings, &results))
}

fn run_test(
    control: &mut Control,
    settings: &TestSettings,
    udp_channel: Option<UdpChannel>,
    booking: Booking,
) -> Result<Results> {
    answer_idle_pings(control)?;
    let mut stream_slots = Vec::new();
    let media = match udp_channel {
        Some(channel) => {
            channel.await_hello(control)?;
            Media::Udp(channel)
        }
        None => {
            let (streams, slots) = booking
                .collect(control, settings)?
                .into_iter()
                .map(|joined| (joined.data, joined.slot))
                .unzip();
            stream_slots = slots;
            Media::Tcp(streams)
        }
    };
    drop(booking);
    control.send(&Message::Start)?;
    let results =
        session::run(control, settings, Side::Server, &media, &mut Pinger::default(), &mut |_| Ok(()));
    drop(stream_slots);
    results
}

/// Serves the idle latency measurement until the client moves on.
fn answer_idle_pings(control: &mut Control) -> Result<()> {
    let deadline = Instant::now() + IDLE_PHASE_LIMIT;
    while Instant::now() < deadline {
        match control.poll()? {
            Some(Message::Ping(id)) => control.send(&Message::Pong(id))?,
            Some(Message::Prepare) => return Ok(()),
            Some(_) => return Err(Error::InvalidMessage("not expected before the test starts")),
            None => {}
        }
    }
    Err(Error::Timeout("waiting for the client to get ready"))
}

fn summarize(settings: &TestSettings, results: &Results) -> String {
    let summaries: Vec<String> = settings
        .traffic
        .directions()
        .iter()
        .map(|&direction| match results.udp.get(&direction) {
            Some(report) => format!("UDP {direction} {} of {} packets lost", report.lost, report.sent()),
            None => {
                let bytes = total_bytes(&results.tcp_bytes(direction));
                format!(
                    "TCP {direction} {}",
                    format::rate(format::bits_per_second(bytes, settings.duration()))
                )
            }
        })
        .collect();
    summaries.join(", ")
}
