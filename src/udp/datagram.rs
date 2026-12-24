//! Layout of the UDP datagrams: token, kind, and for data the sequence number and the
//! sender's clock, followed by filler up to the payload size.

use std::time::Duration;

use crate::protocol::Fields;
use crate::random::incompressible_bytes;

#[cfg(test)]
mod tests;

const KIND_HELLO: u8 = 1;
const KIND_DATA: u8 = 2;
const KIND_WARMUP: u8 = 3;

/// Far above what the rate and duration limits allow, and low enough for safe arithmetic.
const SEQUENCE_LIMIT: u64 = 1 << 48;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Packet {
    pub sequence: u64,
    /// Time since the sender started, on the sender's own clock.
    pub sent_at: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Datagram {
    Hello,
    /// Load sent in the omitted seconds. It has the size of data but is not counted.
    Warmup,
    Data(Packet),
}

pub fn hello(token: u64) -> Vec<u8> {
    let mut bytes = token.to_be_bytes().to_vec();
    bytes.push(KIND_HELLO);
    bytes
}

/// Returns `None` for anything that does not belong to the test with this token.
pub fn decode(bytes: &[u8], token: u64) -> Option<Datagram> {
    let mut fields = Fields(bytes);
    if fields.u64().ok()? != token {
        return None;
    }
    match fields.u8().ok()? {
        KIND_HELLO => Some(Datagram::Hello),
        KIND_WARMUP => Some(Datagram::Warmup),
        KIND_DATA => {
            let sequence = fields.u64().ok()?;
            let sent_at = Duration::from_micros(fields.u64().ok()?);
            (sequence < SEQUENCE_LIMIT).then_some(Datagram::Data(Packet { sequence, sent_at }))
        }
        _ => None,
    }
}

/// Reuses one buffer and only rewrites the header for each packet.
pub struct DatagramWriter {
    token: u64,
    buffer: Vec<u8>,
}

impl DatagramWriter {
    pub fn new(token: u64, payload_bytes: u16) -> Self {
        Self { token, buffer: incompressible_bytes(payload_bytes.into()) }
    }

    pub fn data(&mut self, sequence: u64, sent_at: Duration) -> &[u8] {
        self.write(KIND_DATA, sequence, sent_at)
    }

    pub fn warmup(&mut self) -> &[u8] {
        self.write(KIND_WARMUP, 0, Duration::ZERO)
    }

    fn write(&mut self, kind: u8, sequence: u64, sent_at: Duration) -> &[u8] {
        let sent_at_micros = sent_at.as_micros() as u64;
        let header = self
            .token
            .to_be_bytes()
            .into_iter()
            .chain([kind])
            .chain(sequence.to_be_bytes())
            .chain(sent_at_micros.to_be_bytes());
        for (target, byte) in self.buffer.iter_mut().zip(header) {
            *target = byte;
        }
        &self.buffer
    }
}
