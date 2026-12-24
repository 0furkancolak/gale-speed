//! One paced UDP stream measured by the side that receives it.
//!
//! The TCP control connection stays open next to it. It carries the "ready" signal, the
//! number of packets sent, the report, and tells each side when the other has gone.

use std::io;
use std::net::{IpAddr, SocketAddr, TcpStream, UdpSocket};
use std::thread;
use std::time::{Duration, Instant};

use crate::connection::{
    POLL_INTERVAL, PeerState, is_retryable, peer_state, read_message, send_message, sleep_towards,
};
use crate::error::{Error, Result};
use crate::platform::is_send_queue_full;
use crate::progress::Progress;
use crate::protocol::{PACKET_COUNT_LENGTH, UDP_NOT_RECEIVED, UDP_READY, UdpReport};
use crate::settings::{PAYLOAD_LIMITS_BYTES, UdpSettings};
use arrivals::Arrivals;
use datagram::{Datagram, DatagramWriter};
use pacing::Pacing;

mod arrivals;
pub mod datagram;
mod pacing;

/// One byte longer than any valid datagram, so an oversized one is noticed.
const RECEIVE_BUFFER_LENGTH: usize = *PAYLOAD_LIMITS_BYTES.end() as usize + 1;
const SERVER_HELLO_LIMIT: Duration = Duration::from_secs(5);
/// Longer than the server's limit, so that normally the server decides and both sides
/// report the same reason.
const CLIENT_HELLO_LIMIT: Duration = Duration::from_secs(10);
const UDP_BLOCKED: Error = Error::Timeout("reaching the server over UDP (is a firewall blocking the port?)");
/// Silence after the last packet that is taken as "nothing more is on its way".
const LINGER: Duration = Duration::from_millis(500);
/// How long the end of a test may lag behind the agreed duration.
const FINISH_LIMIT: Duration = Duration::from_secs(5);
const REPORT_LIMIT: Duration = Duration::from_secs(10);
const FULL_QUEUE_PAUSE: Duration = Duration::from_micros(500);

pub struct UdpChannel<'a> {
    pub control: &'a TcpStream,
    pub socket: UdpSocket,
    pub token: u64,
    pub settings: UdpSettings,
    pub duration: Duration,
}

/// Uses the address and port number of the control connection, so one firewall rule per
/// protocol is enough and replies leave from the address the client knows.
pub fn bind_server_socket(control: &TcpStream) -> io::Result<UdpSocket> {
    bind(control.local_addr()?)
}

pub fn connect_client_socket(control: &TcpStream) -> io::Result<UdpSocket> {
    let mut local = control.local_addr()?;
    local.set_port(0);
    let socket = bind(local)?;
    socket.connect(control.peer_addr()?)?;
    Ok(socket)
}

fn bind(mut address: SocketAddr) -> io::Result<UdpSocket> {
    if let IpAddr::V4(ip) = address.ip().to_canonical() {
        address.set_ip(ip.into());
    }
    let socket = UdpSocket::bind(address)?;
    socket.set_read_timeout(Some(POLL_INTERVAL))?;
    socket.set_write_timeout(Some(POLL_INTERVAL))?;
    Ok(socket)
}

fn is_unreachable(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::ConnectionRefused | io::ErrorKind::HostUnreachable | io::ErrorKind::NetworkUnreachable
    )
}

/// Limits how often a busy loop asks the kernel about the control connection.
struct PeriodicCheck {
    next: Instant,
}

impl PeriodicCheck {
    fn starting_at(start: Instant) -> Self {
        Self { next: start }
    }

    fn is_due(&mut self, now: Instant) -> bool {
        let is_due = now >= self.next;
        if is_due {
            self.next = now + POLL_INTERVAL;
        }
        is_due
    }
}

impl UdpChannel<'_> {
    /// Client side: repeats a hello until the server confirms it over TCP. This also opens
    /// the way back through a NAT for download tests.
    pub fn announce(&self) -> Result<()> {
        let hello = datagram::hello(self.token);
        let deadline = Instant::now() + CLIENT_HELLO_LIMIT;
        while Instant::now() < deadline {
            self.send_hello(&hello)?;
            let attempt_deadline = Instant::now() + POLL_INTERVAL;
            match read_message(self.control, attempt_deadline, "waiting for UDP") {
                Ok(UDP_READY) => return Ok(()),
                Ok(UDP_NOT_RECEIVED) => return Err(UDP_BLOCKED),
                Ok(_) => return Err(Error::InvalidMessage("unexpected UDP ready signal")),
                Err(Error::Timeout(_)) => {}
                Err(error) => return Err(error),
            }
        }
        Err(UDP_BLOCKED)
    }

    /// A rejecting firewall makes the system report the previous hello as refused. That is
    /// treated like a lost one, so the user gets the same explanation in both cases.
    fn send_hello(&self, hello: &[u8]) -> Result<()> {
        match self.socket.send(hello) {
            Ok(_) => Ok(()),
            Err(error) if is_retryable(&error) || is_unreachable(&error) => Ok(()),
            Err(error) => Err(error.into()),
        }
    }

    /// Server side: accepts the first hello that has the right token and comes from the
    /// control connection's host, so the server cannot be aimed at someone else.
    pub fn await_client(&self) -> Result<()> {
        let client_ip = self.control.peer_addr()?.ip().to_canonical();
        let deadline = Instant::now() + SERVER_HELLO_LIMIT;
        let mut buffer = [0; RECEIVE_BUFFER_LENGTH];
        while Instant::now() < deadline {
            match self.socket.recv_from(&mut buffer) {
                Ok((length, source)) => {
                    let is_hello = datagram::decode(&buffer[..length], self.token) == Some(Datagram::Hello);
                    if is_hello && source.ip().to_canonical() == client_ip {
                        self.socket.connect(source)?;
                        return send_message(self.control, &UDP_READY);
                    }
                }
                Err(error) if is_retryable(&error) => self.ensure_peer_is_present()?,
                Err(error) => return Err(error.into()),
            }
        }
        send_message(self.control, &UDP_NOT_RECEIVED)?;
        Err(Error::Timeout("waiting for the client's first datagram (is a firewall blocking UDP?)"))
    }

    pub fn send(&self, progress: &mut Progress) -> Result<UdpReport> {
        let sent = self.send_paced(progress)?;
        send_message(self.control, &sent.to_be_bytes())?;
        let deadline = Instant::now() + REPORT_LIMIT;
        let message = read_message(self.control, deadline, "waiting for the report")?;
        UdpReport::decode(&message, sent)
    }

    pub fn receive(&self, progress: &mut Progress) -> Result<UdpReport> {
        let arrivals = self.collect_arrivals(progress)?;
        let deadline = Instant::now() + POLL_INTERVAL;
        let count: [u8; PACKET_COUNT_LENGTH] =
            read_message(self.control, deadline, "waiting for the packet count")?;
        let report = arrivals
            .report(u64::from_be_bytes(count), self.settings.payload_bytes)
            .ok_or(Error::InvalidMessage("fewer packets sent than received"))?;
        send_message(self.control, &report.encode())?;
        Ok(report)
    }

    fn send_paced(&self, progress: &mut Progress) -> Result<u64> {
        let pacing = Pacing::new(&self.settings, self.duration);
        let mut writer = DatagramWriter::new(self.token, self.settings.payload_bytes);
        let start = Instant::now();
        let end = start + self.duration;
        let mut peer_check = PeriodicCheck::starting_at(start);
        let mut now = start;
        let mut sent = 0;
        progress.restart(start);
        while now < end {
            if peer_check.is_due(now) {
                self.ensure_peer_is_present()?;
            }
            let due = pacing.send_offset(sent).map_or(end, |offset| start + offset);
            if due > now {
                sleep_towards(due.min(end));
            } else if self.transmit(writer.data(sent, now.duration_since(start)))? {
                progress.add_bytes(self.settings.payload_bytes.into());
                sent += 1;
            }
            now = Instant::now();
            progress.print_if_due(now)?;
        }
        Ok(sent)
    }

    /// Returns `false` when the local send queue is full and the packet must be retried.
    fn transmit(&self, packet: &[u8]) -> Result<bool> {
        match self.socket.send(packet) {
            Ok(_) => Ok(true),
            Err(error) if is_retryable(&error) => Ok(false),
            Err(error) if is_send_queue_full(&error) => {
                thread::sleep(FULL_QUEUE_PAUSE);
                Ok(false)
            }
            Err(error) => Err(error.into()),
        }
    }

    /// Collects packets until the sender has announced its total and the line went quiet.
    fn collect_arrivals(&self, progress: &mut Progress) -> Result<Arrivals> {
        let mut arrivals = Arrivals::new();
        let mut buffer = [0; RECEIVE_BUFFER_LENGTH];
        let start = Instant::now();
        let deadline = start + self.duration + FINISH_LIMIT;
        let mut peer_check = PeriodicCheck::starting_at(start);
        let mut last_arrival = start;
        let mut now = start;
        progress.restart(start);
        while now < deadline {
            let received = self.receive_packet(&mut buffer)?;
            now = Instant::now();
            if let Some(packet) = received {
                arrivals.record(packet.sequence, packet.sent_at, now.duration_since(start));
                progress.add_bytes(self.settings.payload_bytes.into());
                last_arrival = now;
            }
            progress.print_if_due(now)?;
            let line_is_quiet = now.duration_since(last_arrival) >= LINGER;
            if peer_check.is_due(now) && self.sender_has_finished()? && line_is_quiet {
                return Ok(arrivals);
            }
        }
        Err(Error::Timeout("waiting for the sender to finish"))
    }

    /// Returns `None` when nothing arrived in time or the datagram is not part of the test.
    fn receive_packet(&self, buffer: &mut [u8]) -> Result<Option<datagram::Packet>> {
        let length = match self.socket.recv(buffer) {
            Ok(length) => length,
            Err(error) if is_retryable(&error) => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        if length != usize::from(self.settings.payload_bytes) {
            return Ok(None);
        }
        match datagram::decode(&buffer[..length], self.token) {
            Some(Datagram::Data(packet)) => Ok(Some(packet)),
            _ => Ok(None),
        }
    }

    fn sender_has_finished(&self) -> Result<bool> {
        match peer_state(self.control)? {
            PeerState::Quiet => Ok(false),
            PeerState::MessageWaiting => Ok(true),
            PeerState::Closed => Err(Error::Disconnected),
        }
    }

    fn ensure_peer_is_present(&self) -> Result<()> {
        match peer_state(self.control)? {
            PeerState::Closed => Err(Error::Disconnected),
            PeerState::Quiet | PeerState::MessageWaiting => Ok(()),
        }
    }
}
