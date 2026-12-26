//! Accepts clients and runs one test at a time.

use std::io::{self, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use crate::cli::ServerOptions;
use crate::connection::{Control, prepare, read_message};
use crate::discovery;
use crate::error::{Error, Result};
use crate::flow::Side;
use crate::format;
use crate::key::Key;
use crate::latency::Pinger;
use crate::protocol::{self, AbortReason, Access, Message, OPENING_LENGTH, Opening, Purpose, Rejection};
use crate::random::session_token;
use crate::session::results::{Results, total_tcp, total_udp};
use crate::session::{self, Media};
use crate::settings::{Direction, TcpSettings, TestSettings, Transport};
use crate::tcp::{DataStream, set_buffers};
use crate::udp::{Ends, UdpChannel, bind_server_socket};
use admission::{Admission, Admitted, HANDSHAKE_LIMIT, reject};
use joins::{Booking, JoinDesk, Joined};
use log::Log;
use slot::{SlotGuard, Slots};

mod admission;
mod checks;
mod joins;
mod log;
mod queue;
mod slot;

/// Leaves room for handshakes next to a test with 16 streams in both directions.
const MAX_CONNECTIONS: usize = 64;
const IDLE_PHASE_LIMIT: Duration = Duration::from_secs(5);
const ACCEPT_RETRY_PAUSE: Duration = Duration::from_millis(100);

pub fn run(options: &ServerOptions, output: &mut dyn Write) -> Result<()> {
    let key = Key::load(options.key_file.as_deref()).map_err(Error::Key)?;
    let listener = match options.port {
        0 => listen_on_free_port(options.bind),
        port => TcpListener::bind((options.bind, port)),
    }
    .map_err(Error::Listen)?;
    let address = listener.local_addr().map_err(Error::Listen)?;
    writeln!(output, "Listening on {address}").map_err(Error::Output)?;
    if let Some(port) = options.discovery_port {
        let address = start_discovery(options, port, address.port(), access_for(key.as_ref()))?;
        writeln!(output, "Discoverable on {address}").map_err(Error::Output)?;
    }
    let shared = Shared {
        connection_slots: Arc::new(Slots::new(MAX_CONNECTIONS)),
        admission: Arc::new(Admission {
            key,
            queue: Arc::default(),
            max_wait: options.max_wait,
            max_duration: options.max_duration,
        }),
        join_desk: Arc::default(),
        log: Log::start(io::stderr()).map_err(Error::Listen)?,
    };
    accept_forever(&listener, &shared)
}

/// Finds a port that is free for both protocols. Windows reserves whole ranges for one of them,
/// so a free TCP port says nothing about UDP.
pub fn listen_on_free_port(address: IpAddr) -> io::Result<TcpListener> {
    const ATTEMPTS: usize = 20;
    let attempt = || {
        let udp_socket = UdpSocket::bind((address, 0))?;
        TcpListener::bind((address, udp_socket.local_addr()?.port()))
    };
    let mut listener = attempt();
    for _ in 1..ATTEMPTS {
        if listener.is_ok() {
            break;
        }
        listener = attempt();
    }
    listener
}

fn start_discovery(options: &ServerOptions, port: u16, test_port: u16, access: Access) -> Result<SocketAddr> {
    let own_address = discovery::listening_address(options.bind)?;
    let socket = UdpSocket::bind((own_address, port)).map_err(Error::Listen)?;
    let address = socket.local_addr().map_err(Error::Listen)?;
    let announcement = discovery::announcement(test_port, access);
    discovery::start_answering(socket, announcement).map_err(Error::Listen)?;
    Ok(address)
}

fn access_for(key: Option<&Key>) -> Access {
    if key.is_some() { Access::KeyRequired } else { Access::Open }
}

/// What all connections share.
#[derive(Clone)]
struct Shared {
    connection_slots: Arc<Slots>,
    admission: Arc<Admission>,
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
        Opening::Test => {
            let (turn, admitted) = shared.admission.admit(&stream)?;
            let outcome = match &admitted.purpose {
                Purpose::Test(settings) => serve_test(stream, &admitted, settings, &shared.join_desk),
                Purpose::Latency { .. } => checks::serve_latency(stream, &admitted),
                Purpose::PathMtu => checks::serve_path_mtu(stream, &admitted),
            };
            drop(turn);
            outcome.map(Some)
        }
    }
}

fn read_opening(stream: &TcpStream) -> Result<Opening> {
    let deadline = Instant::now() + HANDSHAKE_LIMIT;
    let opening: [u8; OPENING_LENGTH] = read_message(stream, deadline, "waiting for the handshake")?;
    protocol::decode_opening(&opening).map_err(|rejection| reject(stream, rejection))
}

fn serve_test(
    stream: TcpStream,
    admitted: &Admitted,
    settings: &TestSettings,
    join_desk: &Arc<JoinDesk>,
) -> Result<String> {
    let token = session_token();
    let udp_channel = match settings.transport {
        Transport::Tcp(_) => None,
        Transport::Udp(udp) => {
            let socket =
                bind_server_socket(&stream).map_err(|_| reject(&stream, Rejection::UdpUnavailable))?;
            let ends = Ends::Server { socket, clients: Vec::new() };
            Some(UdpChannel { ends, token, settings: udp, parallel: settings.parallel })
        }
    };
    let booking = JoinDesk::book(join_desk, token);
    admitted.accept(&stream, token)?;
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
    answer_pings(control, Message::Prepare, Instant::now() + IDLE_PHASE_LIMIT)?;
    let mut stream_slots = Vec::new();
    let media = match udp_channel {
        Some(mut channel) => {
            channel.await_hellos(control)?;
            Media::Udp(channel)
        }
        None => {
            let (streams, slots): (Vec<DataStream>, _) = booking
                .collect(control, settings)?
                .into_iter()
                .map(|joined| (joined.data, joined.slot))
                .unzip();
            stream_slots = slots;
            if let Transport::Tcp(TcpSettings { buffer_bytes: Some(bytes), .. }) = settings.transport {
                streams.iter().try_for_each(|data| set_buffers(&data.stream, bytes))?;
            }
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

/// Serves a latency measurement on the idle line until the client sends `end`.
fn answer_pings(control: &mut Control, end: Message, deadline: Instant) -> Result<()> {
    while Instant::now() < deadline {
        match control.poll()? {
            Some(Message::Ping(id)) => control.send(&Message::Pong(id))?,
            Some(message) if message == end => return Ok(()),
            Some(_) => return Err(Error::InvalidMessage("not expected before the test starts")),
            None => {}
        }
    }
    Err(Error::Timeout("waiting for the client to get ready"))
}

fn summarize(settings: &TestSettings, results: &Results) -> String {
    let directions = settings.traffic.directions().iter();
    let summaries: Vec<String> =
        directions.map(|&direction| summarize_direction(settings, results, direction)).collect();
    summaries.join(", ")
}

fn summarize_direction(settings: &TestSettings, results: &Results, direction: Direction) -> String {
    match settings.transport {
        Transport::Tcp(_) => {
            let total = total_tcp(&results.tcp_streams(direction));
            let speed = format::bits_per_second(total.timed, total.elapsed);
            format!("TCP {direction} {}", format::rate(speed))
        }
        Transport::Udp(_) => {
            let total = total_udp(&results.udp_streams(direction));
            format!("UDP {direction} {} of {} packets lost", total.lost, total.sent())
        }
    }
}
