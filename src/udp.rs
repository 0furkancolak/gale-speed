//! Sends and receives paced UDP streams. The receiving side is the one that measures.
//!
//! Every stream has a socket of its own on the client, which makes it a separate flow for the
//! network. The server uses one socket and port for all of them and tells them apart by the
//! number in each datagram. The TCP control connection stays open next to them and carries
//! the numbers of packets sent and the reports.

use std::io;
use std::net::{IpAddr, SocketAddr, TcpStream, UdpSocket};
use std::ops::Range;
use std::thread;
use std::time::{Duration, Instant};

use crate::connection::{Control, POLL_INTERVAL, is_retryable, sleep_towards};
use crate::error::{Error, Result};
use crate::flow::Flow;
use crate::platform::{
    Wait, is_harmless_receive_error, is_send_queue_full, set_read_timeout, within_timeout,
};
use crate::protocol::UdpReport;
use crate::settings::{PAYLOAD_LIMITS_BYTES, UdpSettings, share};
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
    pub ends: Ends,
    pub token: u64,
    pub settings: UdpSettings,
    pub parallel: u8,
}

pub enum Ends {
    /// One connected socket per stream.
    Client(Vec<UdpSocket>),
    /// One socket for all, and the client's address for each stream once it is known.
    Server { socket: UdpSocket, clients: Vec<SocketAddr> },
}

/// The streams that one thread receives.
pub struct Inlet<'a> {
    socket: &'a UdpSocket,
    streams: Range<u8>,
    /// Senders by stream. Empty where the socket is connected and the system checks this.
    clients: &'a [SocketAddr],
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
    set_read_timeout(&socket, POLL_INTERVAL)?;
    socket.set_write_timeout(Some(POLL_INTERVAL))?;
    Ok(socket)
}

/// Whether an earlier datagram did not reach its receiver. Windows calls a refused one a reset.
pub fn is_unreachable(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::ConnectionRefused
            | io::ErrorKind::ConnectionReset
            | io::ErrorKind::HostUnreachable
            | io::ErrorKind::NetworkUnreachable
    )
}

impl UdpChannel {
    /// Client side: shows the server where the client is, and opens the way back through a
    /// NAT for downloads.
    ///
    /// A rejecting firewall makes the system report the previous hello as refused. That is
    /// treated like a lost one, so the user gets the same explanation in both cases.
    pub fn send_hellos(&self) -> Result<()> {
        let Ends::Client(sockets) = &self.ends else { return Ok(()) };
        for (socket, stream) in sockets.iter().zip(0..) {
            let hello = datagram::hello(self.token, stream);
            match within_timeout(socket, Wait::ToWrite, || socket.send(&hello)) {
                Ok(_) => {}
                Err(error) if is_retryable(&error) || is_unreachable(&error) => {}
                Err(error) => return Err(error.into()),
            }
        }
        Ok(())
    }

    /// Server side: accepts the first hello of each stream that has the right token and comes
    /// from the control connection's host, so the server cannot be aimed at someone else.
    pub fn await_hellos(&mut self, control: &mut Control) -> Result<()> {
        let Ends::Server { socket, clients } = &mut self.ends else { return Ok(()) };
        let client_ip = control.stream().peer_addr()?.ip().to_canonical();
        let deadline = Instant::now() + HELLO_LIMIT;
        let mut found = vec![None; self.parallel.into()];
        let mut buffer = [0; RECEIVE_BUFFER_LENGTH];
        while Instant::now() < deadline {
            match within_timeout(&*socket, Wait::ToRead, || socket.recv_from(&mut buffer)) {
                Ok((length, source)) => {
                    if let Some((stream, Datagram::Hello)) = datagram::decode(&buffer[..length], self.token)
                        && source.ip().to_canonical() == client_ip
                        && let Some(client) = found.get_mut(usize::from(stream))
                    {
                        client.get_or_insert(source);
                    }
                }
                Err(error) if is_retryable(&error) || is_harmless_receive_error(&error) => {
                    control.expect_silence()?;
                }
                Err(error) => return Err(error.into()),
            }
            if let Some(all) = found.iter().copied().collect() {
                *clients = all;
                return Ok(());
            }
        }
        Err(Error::NoHello)
    }

    /// How the receiving work is divided among threads.
    pub fn inlets(&self) -> Vec<Inlet<'_>> {
        match &self.ends {
            Ends::Client(sockets) => sockets
                .iter()
                .zip(0..)
                .map(|(socket, stream)| Inlet { socket, streams: stream..stream + 1, clients: &[] })
                .collect(),
            Ends::Server { socket, clients } => vec![Inlet { socket, streams: 0..self.parallel, clients }],
        }
    }

    /// Returns the number of packets sent in the measured time.
    pub fn send(&self, flow: &Flow, stream: u8) -> Result<u64> {
        let start = flow.start();
        let measured_from = start + flow.omit;
        self.send_phase(flow, stream, Phase::Warmup, start, measured_from)?;
        self.send_phase(flow, stream, Phase::Measured, measured_from, start + flow.total)
    }

    fn send_phase(&self, flow: &Flow, stream: u8, phase: Phase, start: Instant, end: Instant) -> Result<u64> {
        let rate_bps = share(self.settings.rate_bps, self.parallel, stream);
        let pacing = Pacing::new(&UdpSettings { rate_bps, ..self.settings }, end - start);
        let mut writer = DatagramWriter::new(self.token, stream, self.settings.payload_bytes);
        let mut now = Instant::now();
        let mut sent = 0;
        while now < end && !flow.is_cancelled() {
            let due = pacing.send_offset(sent).map_or(end, |offset| start + offset);
            if due > now {
                sleep_towards(due.min(end));
            } else if self.transmit(
                stream,
                match phase {
                    Phase::Warmup => writer.warmup(),
                    Phase::Measured => writer.data(sent, now.duration_since(start)),
                },
            )? {
                flow.add_bytes(self.settings.payload_bytes.into());
                sent += 1;
            }
            now = Instant::now();
        }
        Ok(sent)
    }

    /// Returns `false` when the local send queue is full and the packet must be retried.
    fn transmit(&self, stream: u8, packet: &[u8]) -> Result<bool> {
        let stream = usize::from(stream);
        let outcome = match &self.ends {
            Ends::Client(sockets) => {
                let socket = &sockets[stream];
                within_timeout(socket, Wait::ToWrite, || socket.send(packet))
            }
            Ends::Server { socket, clients } => {
                within_timeout(socket, Wait::ToWrite, || socket.send_to(packet, clients[stream]))
            }
        };
        match outcome {
            Ok(_) => Ok(true),
            Err(error) if is_retryable(&error) => Ok(false),
            Err(error) if is_send_queue_full(&error) => {
                thread::sleep(FULL_QUEUE_PAUSE);
                Ok(false)
            }
            Err(error) => Err(error.into()),
        }
    }

    /// Collects packets until the sender has announced its totals and the line went quiet.
    /// Returns the report of every stream of this inlet with its number.
    pub fn receive(&self, flow: &Flow, inlet: &Inlet) -> Result<Vec<(u8, UdpReport)>> {
        let mut arrivals: Vec<Arrivals> = inlet.streams.clone().map(|_| Arrivals::new()).collect();
        let mut buffer = [0; RECEIVE_BUFFER_LENGTH];
        let start = Instant::now();
        let mut last_arrival = start;
        loop {
            let received = self.receive_datagram(inlet, &mut buffer)?;
            let now = Instant::now();
            if let Some((stream, datagram)) = received {
                flow.start();
                flow.add_bytes(self.settings.payload_bytes.into());
                last_arrival = now;
                if let Datagram::Data(packet) = datagram {
                    let position = usize::from(stream - inlet.streams.start);
                    arrivals[position].record(packet.sequence, packet.sent_at, now.duration_since(start));
                }
            }
            if now.duration_since(last_arrival) >= LINGER
                && let Some(sent) = announced_totals(flow, &inlet.streams)
            {
                return self.report(inlet, &arrivals, &sent);
            }
            if flow.is_cancelled() {
                return Err(Error::Disconnected);
            }
        }
    }

    fn report(&self, inlet: &Inlet, arrivals: &[Arrivals], sent: &[u64]) -> Result<Vec<(u8, UdpReport)>> {
        let streams = inlet.streams.clone().zip(arrivals).zip(sent);
        streams
            .map(|((stream, arrivals), sent)| {
                let report = arrivals.report(*sent, self.settings.payload_bytes);
                Ok((stream, report.ok_or(Error::InvalidMessage("fewer packets sent than received"))?))
            })
            .collect()
    }

    /// Returns `None` when nothing arrived in time or the datagram is not part of the test.
    fn receive_datagram(&self, inlet: &Inlet, buffer: &mut [u8]) -> Result<Option<(u8, Datagram)>> {
        let received = within_timeout(inlet.socket, Wait::ToRead, || inlet.socket.recv_from(buffer));
        let (length, source) = match received {
            Ok(received) => received,
            Err(error) if is_retryable(&error) || is_harmless_receive_error(&error) => return Ok(None),
            Err(error) => return Err(error.into()),
        };
        if length != usize::from(self.settings.payload_bytes) {
            return Ok(None);
        }
        Ok(datagram::decode(&buffer[..length], self.token).filter(|(stream, datagram)| {
            matches!(datagram, Datagram::Data(_) | Datagram::Warmup)
                && inlet.streams.contains(stream)
                && inlet.clients.get(usize::from(*stream)).is_none_or(|client| *client == source)
        }))
    }
}

fn announced_totals(flow: &Flow, streams: &Range<u8>) -> Option<Vec<u64>> {
    streams.clone().map(|stream| flow.packet_counts.get(usize::from(stream))?.get().copied()).collect()
}
