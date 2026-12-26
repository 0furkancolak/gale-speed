//! Finds the largest packet that reaches the server in one piece.
//!
//! The client sends UDP probes of different sizes that no router may split, and the server
//! answers each one with a small datagram.

use std::net::{SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use crate::connection::{Control, is_retryable};
use crate::error::{Error, Result};
use crate::platform::{forbid_fragments, is_harmless_receive_error, is_too_long};
use crate::protocol::Message;
use crate::udp::datagram::{self, Datagram};
use crate::udp::is_unreachable;

#[cfg(test)]
mod tests;

const LARGEST_PACKET: usize = 65_535;
const UDP_HEADER: usize = 8;
const IPV4_HEADER: usize = 20;
const IPV6_HEADER: usize = 40;
const SMALLEST_PAYLOAD: usize = 64;

/// A single lost probe must not look like a size that does not fit.
const TRIES: usize = 3;
const FIRST_PATIENCE: Duration = Duration::from_secs(1);
const LEAST_PATIENCE: Duration = Duration::from_millis(200);
/// Patience in round trips.
const ROUND_TRIPS: u32 = 4;

/// Client side: returns the path MTU, headers included.
pub fn measure(socket: &UdpSocket, token: u64) -> Result<usize> {
    let headers = header_length(socket.peer_addr()?);
    forbid_fragments(socket)?;
    let mut prober = Prober { socket, token, next_id: 0, patience: FIRST_PATIENCE };
    if !prober.fits(SMALLEST_PAYLOAD)? {
        return Err(Error::Timeout("reaching the server over UDP (is a firewall blocking the port?)"));
    }
    let payload =
        largest_fitting(SMALLEST_PAYLOAD, LARGEST_PACKET - headers, |payload| prober.fits(payload))?;
    Ok(payload + headers)
}

fn header_length(server: SocketAddr) -> usize {
    let ip_header = if server.ip().to_canonical().is_ipv4() { IPV4_HEADER } else { IPV6_HEADER };
    ip_header + UDP_HEADER
}

/// Binary search. `known` must fit already.
fn largest_fitting(
    known: usize,
    largest: usize,
    mut fits: impl FnMut(usize) -> Result<bool>,
) -> Result<usize> {
    let (mut fitting, mut upper) = (known, largest);
    while fitting < upper {
        let middle = (fitting + upper).div_ceil(2);
        if fits(middle)? {
            fitting = middle;
        } else {
            upper = middle - 1;
        }
    }
    Ok(fitting)
}

struct Prober<'a> {
    socket: &'a UdpSocket,
    token: u64,
    next_id: u64,
    patience: Duration,
}

impl Prober<'_> {
    fn fits(&mut self, payload: usize) -> Result<bool> {
        for _ in 0..TRIES {
            let id = self.next_id;
            self.next_id += 1;
            let sent_at = Instant::now();
            // Refused by this machine, or by a router that reported an earlier probe.
            if !can_go_on(self.socket.send(&datagram::probe(self.token, id, payload)))? {
                continue;
            }
            if self.is_answered(id, sent_at + self.patience)? {
                self.patience = (sent_at.elapsed() * ROUND_TRIPS).clamp(LEAST_PATIENCE, FIRST_PATIENCE);
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn is_answered(&self, id: u64, deadline: Instant) -> Result<bool> {
        let mut buffer = [0; SMALLEST_PAYLOAD];
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Ok(false);
            }
            self.socket.set_read_timeout(Some(remaining))?;
            let length = match self.socket.recv(&mut buffer) {
                Ok(length) => length,
                Err(error) => {
                    can_go_on(Err(error))?;
                    continue;
                }
            };
            if datagram::decode(&buffer[..length], self.token) == Some((0, Datagram::ProbeReply(id))) {
                return Ok(true);
            }
        }
    }
}

/// Whether a datagram left. Failures that a probe may cause are no errors.
fn can_go_on(outcome: std::io::Result<usize>) -> Result<bool> {
    match outcome {
        Ok(_) => Ok(true),
        Err(error) if is_too_long(&error) || is_unreachable(&error) || is_retryable(&error) => Ok(false),
        Err(error) => Err(error.into()),
    }
}

/// Server side: answers probes from the client's address until it is done.
pub fn answer(socket: &UdpSocket, token: u64, control: &mut Control, deadline: Instant) -> Result<()> {
    let client_ip = control.stream().peer_addr()?.ip().to_canonical();
    let mut buffer = vec![0; LARGEST_PACKET];
    while Instant::now() < deadline {
        match socket.recv_from(&mut buffer) {
            Ok((length, source)) => {
                if let Some((_, Datagram::Probe(id))) = datagram::decode(&buffer[..length], token)
                    && source.ip().to_canonical() == client_ip
                {
                    // A lost answer is asked for again.
                    let _ = socket.send_to(&datagram::probe_reply(token, id), source);
                }
            }
            Err(error) if is_retryable(&error) || is_harmless_receive_error(&error) => {
                match control.poll()? {
                    Some(Message::Done) => return Ok(()),
                    Some(_) => return Err(Error::InvalidMessage("expected the end of the probes")),
                    None => {}
                }
            }
            Err(error) => return Err(error.into()),
        }
    }
    Err(Error::Timeout("measuring the path MTU"))
}
