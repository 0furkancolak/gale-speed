use std::fmt;
use std::time::Duration;

use super::{Fields, Malformed, decode_direction, encode_direction};
use crate::settings::Direction;

#[cfg(test)]
mod tests;

const NUMBER_COUNT: usize = 6;
pub const MESSAGE_LENGTH: usize = 3 + NUMBER_COUNT * size_of::<u64>();

mod kind {
    pub const PING: u8 = 1;
    pub const PONG: u8 = 2;
    pub const PREPARE: u8 = 3;
    pub const START: u8 = 4;
    pub const STREAM_REPORT: u8 = 5;
    pub const PACKET_COUNT: u8 = 6;
    pub const UDP_REPORT: u8 = 7;
    pub const ABORT_UDP_BLOCKED: u8 = 8;
    pub const ABORT_STALLED: u8 = 9;
    pub const DONE: u8 = 10;
}

/// What travels over the control connection once a test is accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message {
    /// The client measures how long the matching pong takes.
    Ping(u64),
    Pong(u64),
    /// The client has measured the idle latency and now opens its data streams.
    Prepare,
    /// The server has everything it needs and traffic may flow.
    Start,
    /// The receiver of a TCP stream tells how much it counted.
    StreamReport {
        direction: Direction,
        index: u8,
        bytes: u64,
    },
    /// The UDP sender tells how many packets it sent in the measured time.
    PacketCount {
        direction: Direction,
        packets: u64,
    },
    /// The UDP receiver tells what it measured.
    UdpReport {
        direction: Direction,
        report: UdpReport,
    },
    /// The server gives up, and this is why.
    Abort(AbortReason),
    /// The server has all results; the client may leave.
    Done,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AbortReason {
    UdpBlocked,
    Stalled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UdpReport {
    pub received: u64,
    pub received_bytes: u64,
    pub lost: u64,
    pub reordered: u64,
    pub duplicates: u64,
    pub jitter: Duration,
}

impl UdpReport {
    pub fn sent(&self) -> u64 {
        self.received.saturating_add(self.lost)
    }
}

impl Message {
    pub fn encode(&self) -> [u8; MESSAGE_LENGTH] {
        match *self {
            Self::Ping(id) => assemble(kind::PING, None, 0, &[id]),
            Self::Pong(id) => assemble(kind::PONG, None, 0, &[id]),
            Self::Prepare => assemble(kind::PREPARE, None, 0, &[]),
            Self::Start => assemble(kind::START, None, 0, &[]),
            Self::StreamReport { direction, index, bytes } => {
                assemble(kind::STREAM_REPORT, Some(direction), index, &[bytes])
            }
            Self::PacketCount { direction, packets } => {
                assemble(kind::PACKET_COUNT, Some(direction), 0, &[packets])
            }
            Self::UdpReport { direction, report } => {
                assemble(kind::UDP_REPORT, Some(direction), 0, &report.numbers())
            }
            Self::Abort(AbortReason::UdpBlocked) => assemble(kind::ABORT_UDP_BLOCKED, None, 0, &[]),
            Self::Abort(AbortReason::Stalled) => assemble(kind::ABORT_STALLED, None, 0, &[]),
            Self::Done => assemble(kind::DONE, None, 0, &[]),
        }
    }

    pub(crate) fn decode(bytes: &[u8; MESSAGE_LENGTH]) -> Result<Self, Malformed> {
        let mut fields = Fields(bytes);
        let kind = fields.u8()?;
        let direction = decode_direction(fields.u8()?);
        let index = fields.u8()?;
        match kind {
            kind::PING => Ok(Self::Ping(fields.u64()?)),
            kind::PONG => Ok(Self::Pong(fields.u64()?)),
            kind::PREPARE => Ok(Self::Prepare),
            kind::START => Ok(Self::Start),
            kind::STREAM_REPORT => {
                Ok(Self::StreamReport { direction: direction?, index, bytes: fields.u64()? })
            }
            kind::PACKET_COUNT => Ok(Self::PacketCount { direction: direction?, packets: fields.u64()? }),
            kind::UDP_REPORT => {
                Ok(Self::UdpReport { direction: direction?, report: UdpReport::from_fields(&mut fields)? })
            }
            kind::ABORT_UDP_BLOCKED => Ok(Self::Abort(AbortReason::UdpBlocked)),
            kind::ABORT_STALLED => Ok(Self::Abort(AbortReason::Stalled)),
            kind::DONE => Ok(Self::Done),
            _ => Err(Malformed),
        }
    }
}

impl UdpReport {
    fn numbers(&self) -> [u64; NUMBER_COUNT] {
        let jitter_micros = u64::try_from(self.jitter.as_micros()).unwrap_or(u64::MAX);
        [self.received, self.received_bytes, self.lost, self.reordered, self.duplicates, jitter_micros]
    }

    fn from_fields(fields: &mut Fields) -> Result<Self, Malformed> {
        Ok(Self {
            received: fields.u64()?,
            received_bytes: fields.u64()?,
            lost: fields.u64()?,
            reordered: fields.u64()?,
            duplicates: fields.u64()?,
            jitter: Duration::from_micros(fields.u64()?),
        })
    }
}

impl fmt::Display for AbortReason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::UdpBlocked => "none of our UDP packets arrived (is a firewall blocking the port?)",
            Self::Stalled => "no test data moved for several seconds",
        })
    }
}

fn assemble(kind: u8, direction: Option<Direction>, index: u8, numbers: &[u64]) -> [u8; MESSAGE_LENGTH] {
    let header = [kind, direction.map_or(0, encode_direction), index];
    let body = numbers.iter().flat_map(|number| number.to_be_bytes());
    let mut bytes = [0; MESSAGE_LENGTH];
    for (target, byte) in bytes.iter_mut().zip(header.into_iter().chain(body)) {
        *target = byte;
    }
    bytes
}
