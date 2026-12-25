//! Layout of the UDP datagrams: token, kind, stream number, and for data the sequence number and the
//! sender's clock, followed by filler up to the payload size.

use std::time::Duration;

use crate::protocol::Fields;
use crate::random::incompressible_bytes;

#[cfg(test)]
mod tests;

const KIND_HELLO: u8 = 1;
const KIND_DATA: u8 = 2;
const KIND_WARMUP: u8 = 3;
const KIND_PROBE: u8 = 4;
const KIND_PROBE_REPLY: u8 = 5;

/// Neither probes nor their replies belong to a stream.
const NO_STREAM: u8 = 0;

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
    /// Asks whether a datagram of its size arrives.
    Probe(u64),
    ProbeReply(u64),
}

pub fn hello(token: u64, stream: u8) -> Vec<u8> {
    let mut bytes = token.to_be_bytes().to_vec();
    bytes.extend([KIND_HELLO, stream]);
    bytes
}

/// Filled up to `payload` bytes.
pub fn probe(token: u64, id: u64, payload: usize) -> Vec<u8> {
    let mut bytes = numbered(token, KIND_PROBE, id);
    bytes.resize(payload.max(bytes.len()), 0);
    bytes
}

/// Never longer than the probe it answers.
pub fn probe_reply(token: u64, id: u64) -> Vec<u8> {
    numbered(token, KIND_PROBE_REPLY, id)
}

fn numbered(token: u64, kind: u8, id: u64) -> Vec<u8> {
    let mut bytes = token.to_be_bytes().to_vec();
    bytes.extend([kind, NO_STREAM]);
    bytes.extend(id.to_be_bytes());
    bytes
}

/// Returns the number of the stream and the content, or `None` for anything that does not
/// belong to the test with this token.
pub fn decode(bytes: &[u8], token: u64) -> Option<(u8, Datagram)> {
    let mut fields = Fields(bytes);
    if fields.u64().ok()? != token {
        return None;
    }
    let kind = fields.u8().ok()?;
    let stream = fields.u8().ok()?;
    let datagram = match kind {
        KIND_HELLO => Some(Datagram::Hello),
        KIND_WARMUP => Some(Datagram::Warmup),
        KIND_PROBE => Some(Datagram::Probe(fields.u64().ok()?)),
        KIND_PROBE_REPLY => Some(Datagram::ProbeReply(fields.u64().ok()?)),
        KIND_DATA => {
            let sequence = fields.u64().ok()?;
            let sent_at = Duration::from_micros(fields.u64().ok()?);
            (sequence < SEQUENCE_LIMIT).then_some(Datagram::Data(Packet { sequence, sent_at }))
        }
        _ => None,
    };
    Some((stream, datagram?))
}

/// Reuses one buffer and only rewrites the header for each packet.
pub struct DatagramWriter {
    token: u64,
    stream: u8,
    buffer: Vec<u8>,
}

impl DatagramWriter {
    pub fn new(token: u64, stream: u8, payload_bytes: u16) -> Self {
        Self { token, stream, buffer: incompressible_bytes(payload_bytes.into()) }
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
            .chain([kind, self.stream])
            .chain(sequence.to_be_bytes())
            .chain(sent_at_micros.to_be_bytes());
        for (target, byte) in self.buffer.iter_mut().zip(header) {
            *target = byte;
        }
        &self.buffer
    }
}
