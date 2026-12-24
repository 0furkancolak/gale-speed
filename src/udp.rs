//! Sends and receives paced UDP streams. The receiving side is the one that measures.
//!
//! One socket serves both directions. The TCP control connection stays open next to it and
//! carries the number of packets sent and the reports.

use std::io;
use std::net::{IpAddr, SocketAddr, TcpStream, UdpSocket};
use std::thread;
use std::time::{Duration, Instant};

use crate::connection::{Control, POLL_INTERVAL, is_retryable, sleep_towards};
use crate::error::{Error, Result};
use crate::flow::Flow;
use crate::platform::is_send_queue_full;
use crate::protocol::UdpReport;
use crate::settings::{PAYLOAD_LIMITS_BYTES, UdpSettings};
use arrivals::Arrivals;
use datagram::{Datagram, DatagramWriter};
use pacing::Pacing;

mod arrivals;
pub mod datagram;
mod pacing;

/// One byte longer than any valid datagram, so an oversized one is noticed.
const RECEIVE_BUFFER_LENGTH: usize = *PAYLOAD_LIMITS_BYTES.end() as usize + 1;
const HELLO_LIMIT: Duration = Duration::from_secs(5);
/// Silence after the last packet that is taken as "nothing more is on its way".
const LINGER: Duration = Duration::from_millis(500);
const FULL_QUEUE_PAUSE: Duration = Duration::from_micros(500);

pub struct UdpChannel {
    pub socket: UdpSocket,
    pub token: u64,
    pub settings: UdpSettings,
}

#[derive(Clone, Copy)]
enum Phase {
    Warmup,
    Measured,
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

impl UdpChannel {
    /// Client side: shows the server where the client is, and opens the way back through a
    /// NAT for downloads.
    ///
    /// A rejecting firewall makes the system report the previous hello as refused. That is
    /// treated like a lost one, so the user gets the same explanation in both cases.
    pub fn send_hello(&self) -> Result<()> {
        match self.socket.send(&datagram::hello(self.token)) {
            Ok(_) => Ok(()),
            Err(error) if is_retryable(&error) || is_unreachable(&error) => Ok(()),
            Err(error) => Err(error.into()),
        }
    }

    /// Server side: accepts the first hello that has the right token and comes from the
    /// control connection's host, so the server cannot be aimed at someone else.
    pub fn await_hello(&self, control: &mut Control) -> Result<()> {
        let client_ip = control.stream().peer_addr()?.ip().to_canonical();
        let deadline = Instant::now() + HELLO_LIMIT;
        let mut buffer = [0; RECEIVE_BUFFER_LENGTH];
        while Instant::now() < deadline {
            match self.socket.recv_from(&mut buffer) {
                Ok((length, source)) => {
                    let is_hello = datagram::decode(&buffer[..length], self.token) == Some(Datagram::Hello);
                    if is_hello && source.ip().to_canonical() == client_ip {
                        return Ok(self.socket.connect(source)?);
                    }
                }
                Err(error) if is_retryable(&error) => control.expect_silence()?,
                Err(error) => return Err(error.into()),
            }
        }
        Err(Error::NoHello)
    }

    /// Returns the number of packets sent in the measured time.
    pub fn send(&self, flow: &Flow) -> Result<u64> {
        let start = flow.start();
        let measured_from = start + flow.omit;
        self.send_phase(flow, Phase::Warmup, start, measured_from)?;
        self.send_phase(flow, Phase::Measured, measured_from, start + flow.total)
    }

    fn send_phase(&self, flow: &Flow, phase: Phase, start: Instant, end: Instant) -> Result<u64> {
        let pacing = Pacing::new(&self.settings, end - start);
        let mut writer = DatagramWriter::new(self.token, self.settings.payload_bytes);
        let mut now = Instant::now();
        let mut sent = 0;
        while now < end && !flow.is_cancelled() {
            let due = pacing.send_offset(sent).map_or(end, |offset| start + offset);
            if due > now {
                sleep_towards(due.min(end));
            } else if self.transmit(match phase {
                Phase::Warmup => writer.warmup(),
                Phase::Measured => writer.data(sent, now.duration_since(start)),
            })? {
                flow.add_bytes(self.settings.payload_bytes.into());
                sent += 1;
            }
            now = Instant::now();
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
    pub fn receive(&self, flow: &Flow) -> Result<UdpReport> {
        let mut arrivals = Arrivals::new();
        let mut buffer = [0; RECEIVE_BUFFER_LENGTH];
        let start = Instant::now();
        let mut last_arrival = start;
        loop {
            let received = self.receive_datagram(&mut buffer)?;
            let now = Instant::now();
            if let Some(datagram) = received {
                flow.start();
                flow.add_bytes(self.settings.payload_bytes.into());
                last_arrival = now;
                if let Datagram::Data(packet) = datagram {
                    arrivals.record(packet.sequence, packet.sent_at, now.duration_since(start));
                }
            }
            let line_is_quiet = now.duration_since(last_arrival) >= LINGER;
            match flow.packet_count.get() {
                Some(&sent) if line_is_quiet => {
                    return arrivals
                        .report(sent, self.settings.payload_bytes)
                        .ok_or(Error::InvalidMessage("fewer packets sent than received"));
                }
                _ if flow.is_cancelled() => return Err(Error::Disconnected),
                _ => {}
            }
        }
    }

    /// Returns `None` when nothing arrived in time or the datagram is not part of the test.
    fn receive_datagram(&self, buffer: &mut [u8]) -> Result<Option<Datagram>> {
        let length = match self.socket.recv(buffer) {
            Ok(length) => length,
            Err(error) if is_retryable(&error) => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        if length != usize::from(self.settings.payload_bytes) {
            return Ok(None);
        }
        Ok(datagram::decode(&buffer[..length], self.token)
            .filter(|datagram| matches!(datagram, Datagram::Data(_) | Datagram::Warmup)))
    }
}
