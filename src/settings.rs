//! What a single test measures, and the limits both sides enforce.

use std::fmt;
use std::ops::RangeInclusive;
use std::time::Duration;

#[cfg(test)]
mod tests;

pub const DURATION_LIMITS_SECS: RangeInclusive<u16> = 1..=300;
pub const OMIT_LIMITS_SECS: RangeInclusive<u8> = 0..=60;
pub const PARALLEL_LIMITS: RangeInclusive<u8> = 1..=16;
/// Each stream's share of a fixed amount. The first chunk of a stream only starts the clock, so
/// a smaller share would leave nothing to calculate a speed from.
pub const LEAST_STREAM_AMOUNT_BYTES: u64 = 1_000_000;
pub const MOST_AMOUNT_BYTES: u64 = 1_000_000_000_000;
pub const BUFFER_LIMITS_BYTES: RangeInclusive<u32> = 4_000..=67_108_864;
pub const RATE_LIMITS_BPS: RangeInclusive<u64> = 10_000..=10_000_000_000;
/// The upper bound is the largest payload of a 9000 byte jumbo frame.
pub const PAYLOAD_LIMITS_BYTES: RangeInclusive<u16> = 64..=8972;

/// Data flow as seen from the client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Direction {
    Upload,
    Download,
}

/// The directions one test loads at the same time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Traffic {
    OneWay(Direction),
    BothWays,
}

impl Traffic {
    pub fn directions(self) -> &'static [Direction] {
        match self {
            Self::OneWay(Direction::Upload) => &[Direction::Upload],
            Self::OneWay(Direction::Download) => &[Direction::Download],
            Self::BothWays => &[Direction::Upload, Direction::Download],
        }
    }

    pub fn includes(self, direction: Direction) -> bool {
        self.directions().contains(&direction)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UdpSettings {
    pub rate_bps: u64,
    pub payload_bytes: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TcpSettings {
    /// Target per direction, shared by its streams. Without it they go as fast as they can.
    pub rate_bps: Option<u64>,
    /// Size of the socket buffers, which limits the TCP window.
    pub buffer_bytes: Option<u32>,
    /// Amount per direction, shared by its streams. The test ends when it has arrived.
    pub amount_bytes: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    Tcp(TcpSettings),
    Udp(UdpSettings),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TestSettings {
    pub transport: Transport,
    pub traffic: Traffic,
    /// Measured time without the omitted seconds, or the time limit for a fixed amount.
    pub duration_secs: u16,
    /// Seconds of traffic before the measurement starts.
    pub omit_secs: u8,
    /// Streams per direction.
    pub parallel: u8,
}

impl TestSettings {
    pub fn duration(&self) -> Duration {
        Duration::from_secs(self.duration_secs.into())
    }

    pub fn omit(&self) -> Duration {
        Duration::from_secs(self.omit_secs.into())
    }

    /// How long traffic flows in all.
    pub fn total(&self) -> Duration {
        self.omit() + self.duration()
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        if !DURATION_LIMITS_SECS.contains(&self.duration_secs) {
            return Err("duration must be between 1 and 300 seconds");
        }
        if !OMIT_LIMITS_SECS.contains(&self.omit_secs) {
            return Err("omitted time must be between 0 and 60 seconds");
        }
        if !PARALLEL_LIMITS.contains(&self.parallel) {
            return Err("parallel streams must be between 1 and 16");
        }
        match self.transport {
            Transport::Tcp(tcp) if tcp.amount_bytes.is_some() && self.omit_secs > 0 => {
                Err("a fixed amount cannot be combined with omitted time")
            }
            Transport::Tcp(tcp) => tcp.validate(self.parallel),
            Transport::Udp(udp) => udp.validate(),
        }
    }
}

impl Transport {
    pub fn amount_bytes(&self) -> Option<u64> {
        match self {
            Self::Tcp(tcp) => tcp.amount_bytes,
            Self::Udp(_) => None,
        }
    }
}

impl TcpSettings {
    fn validate(&self, streams: u8) -> Result<(), &'static str> {
        if self.rate_bps.is_some_and(|rate| !RATE_LIMITS_BPS.contains(&rate)) {
            return Err(RATE_VIOLATION);
        }
        if self.buffer_bytes.is_some_and(|size| !BUFFER_LIMITS_BYTES.contains(&size)) {
            return Err("buffer must be between 4K and 64M (4000 to 67108864 bytes)");
        }
        let amount_limits = LEAST_STREAM_AMOUNT_BYTES * u64::from(streams)..=MOST_AMOUNT_BYTES;
        if self.amount_bytes.is_some_and(|amount| !amount_limits.contains(&amount)) {
            return Err("amount must be at least 1M bytes per stream and at most 1000G bytes");
        }
        Ok(())
    }
}

/// The part of a direction's total that one of its streams takes on. The parts add up to
/// the total exactly.
pub fn share(total: u64, parallel: u8, index: u8) -> u64 {
    let (streams, index) = (u64::from(parallel), u64::from(index));
    total / streams + u64::from(index < total % streams)
}

const RATE_VIOLATION: &str = "rate must be between 10K and 10G bits per second";

impl UdpSettings {
    fn validate(&self) -> Result<(), &'static str> {
        if !RATE_LIMITS_BPS.contains(&self.rate_bps) {
            return Err(RATE_VIOLATION);
        }
        if !PAYLOAD_LIMITS_BYTES.contains(&self.payload_bytes) {
            return Err("payload must be between 64 and 8972 bytes");
        }
        Ok(())
    }
}

impl fmt::Display for Direction {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Upload => "upload",
            Self::Download => "download",
        })
    }
}

impl fmt::Display for Traffic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OneWay(direction) => direction.fmt(f),
            Self::BothWays => f.write_str("both"),
        }
    }
}

impl fmt::Display for Transport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Tcp(_) => "TCP",
            Self::Udp(_) => "UDP",
        })
    }
}
