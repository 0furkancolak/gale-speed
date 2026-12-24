//! Accepts clients and runs one test at a time.

use std::fmt;
use std::io::{self, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use crate::cli::ServerOptions;
use crate::connection::{prepare, read_message, send_message};
use crate::error::{Error, Result};
use crate::format;
use crate::progress::Progress;
use crate::protocol::{self, REQUEST_LENGTH, Rejection, Response};
use crate::random::session_token;
use crate::settings::{Direction, TestSettings, Transport, UdpSettings};
use crate::tcp;
use crate::udp::{self, UdpChannel};
use slot::Slots;

mod slot;

const MAX_CONNECTIONS: usize = 32;
const CONCURRENT_TESTS: usize = 1;
const HANDSHAKE_LIMIT: Duration = Duration::from_secs(5);
/// Longer than a finished test needs to wind down, so back-to-back tests are not refused.
const TEST_SLOT_WAIT: Duration = Duration::from_secs(3);
const ACCEPT_RETRY_PAUSE: Duration = Duration::from_millis(100);

pub fn run(options: &ServerOptions, output: &mut dyn Write) -> Result<()> {
    let listener = TcpListener::bind((options.bind, options.port)).map_err(Error::Listen)?;
    let address = listener.local_addr().map_err(Error::Listen)?;
    writeln!(output, "Listening on {address}").map_err(Error::Output)?;
    accept_forever(&listener)
}

fn accept_forever(listener: &TcpListener) -> ! {
    let connection_slots = Arc::new(Slots::new(MAX_CONNECTIONS));
    let test_slots = Arc::new(Slots::new(CONCURRENT_TESTS));
    loop {
        match listener.accept() {
            Ok((stream, peer)) => {
                spawn_session(stream, peer, &connection_slots, &test_slots);
            }
            Err(error) => {
                log(format_args!("cannot accept a connection: {error}"));
                thread::sleep(ACCEPT_RETRY_PAUSE);
            }
        }
    }
}

fn spawn_session(
    stream: TcpStream,
    peer: SocketAddr,
    connection_slots: &Arc<Slots>,
    test_slots: &Arc<Slots>,
) {
    let Some(connection_slot) = Slots::acquire(connection_slots, Duration::ZERO) else {
        log(format_args!("{peer}: dropped, too many connections"));
        return;
    };
    let test_slots = Arc::clone(test_slots);
    let session = move || {
        let _connection_slot = connection_slot;
        match serve(&stream, &test_slots) {
            Ok(summary) => log(format_args!("{peer}: {summary}")),
            Err(error) => log(format_args!("{peer}: {error}")),
        }
    };
    if let Err(error) = thread::Builder::new().spawn(session) {
        log(format_args!("{peer}: cannot start a thread: {error}"));
    }
}

fn serve(stream: &TcpStream, test_slots: &Arc<Slots>) -> Result<String> {
    prepare(stream)?;
    let settings = read_request(stream)?;
    let Some(_test_slot) = Slots::acquire(test_slots, TEST_SLOT_WAIT) else {
        return Err(reject(stream, Rejection::Busy));
    };
    match settings.transport {
        Transport::Tcp => serve_tcp(stream, &settings),
        Transport::Udp(udp) => serve_udp(stream, &settings, udp),
    }
}

fn read_request(stream: &TcpStream) -> Result<TestSettings> {
    let deadline = Instant::now() + HANDSHAKE_LIMIT;
    let request: [u8; REQUEST_LENGTH] = read_message(stream, deadline, "waiting for the handshake")?;
    protocol::decode_request(&request).map_err(|rejection| reject(stream, rejection))
}

fn accept(stream: &TcpStream, token: u64) -> Result<()> {
    send_message(stream, &protocol::encode_response(Response::Accepted { token }))
}

/// Tells the client why, and returns the error to log. A client that has already gone does
/// not change the reason.
fn reject(stream: &TcpStream, rejection: Rejection) -> Error {
    let response = protocol::encode_response(Response::Rejected(rejection));
    let _ = send_message(stream, &response);
    Error::Rejected(rejection)
}

fn serve_tcp(stream: &TcpStream, settings: &TestSettings) -> Result<String> {
    accept(stream, session_token())?;
    let mut silent = io::sink();
    let mut progress = Progress::new(&mut silent, settings.duration());
    let report = match settings.direction {
        Direction::Upload => tcp::receive(stream, settings.duration(), &mut progress),
        Direction::Download => tcp::send(stream, settings.duration(), &mut progress),
    }?;
    let speed = format::bits_per_second(report.bytes, report.elapsed);
    Ok(format!("TCP {} {}", settings.direction, format::rate(speed)))
}

fn serve_udp(stream: &TcpStream, settings: &TestSettings, udp: UdpSettings) -> Result<String> {
    let socket = udp::bind_server_socket(stream).map_err(|_| reject(stream, Rejection::UdpUnavailable))?;
    let channel = UdpChannel {
        control: stream,
        socket,
        token: session_token(),
        settings: udp,
        duration: settings.duration(),
    };
    accept(stream, channel.token)?;
    channel.await_client()?;
    let mut silent = io::sink();
    let mut progress = Progress::new(&mut silent, settings.duration());
    let report = match settings.direction {
        Direction::Upload => channel.receive(&mut progress),
        Direction::Download => channel.send(&mut progress),
    }?;
    Ok(format!("UDP {} {} of {} packets lost", settings.direction, report.lost, report.sent()))
}

fn log(message: fmt::Arguments) {
    // One write per line keeps lines of parallel sessions whole. The server goes on working
    // when nobody reads its log.
    let line = format!("{message}\n");
    let _ = io::stderr().write_all(line.as_bytes());
}
