//! What a single test measures, and the limits both sides enforce.

use std::fmt;
use std::ops::RangeInclusive;
use std::time::Duration;

#[cfg(test)]
mod tests;

pub const DURATION_LIMITS_SECS: RangeInclusive<u16> = 1..=300;
pub const RATE_LIMITS_BPS: RangeInclusive<u64> = 10_000..=10_000_000_000;
/// The upper bound is the largest payload of a 9000 byte jumbo frame.
pub const PAYLOAD_LIMITS_BYTES: RangeInclusive<u16> = 64..=8972;

/// Data flow as seen from the client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    Upload,
    Download,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UdpSettings {
    pub rate_bps: u64,
    pub payload_bytes: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    Tcp,
    Udp(UdpSettings),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TestSettings {
    pub transport: Transport,
    pub direction: Direction,
    pub duration_secs: u16,
}

impl TestSettings {
    pub fn duration(&self) -> Duration {
        Duration::from_secs(self.duration_secs.into())
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        if !DURATION_LIMITS_SECS.contains(&self.duration_secs) {
            return Err("duration must be between 1 and 300 seconds");
        }
        match self.transport {
            Transport::Tcp => Ok(()),
            Transport::Udp(udp) => udp.validate(),
        }
    }
}

impl UdpSettings {
    fn validate(&self) -> Result<(), &'static str> {
        if !RATE_LIMITS_BPS.contains(&self.rate_bps) {
            return Err("rate must be between 10K and 10G bits per second");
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

impl fmt::Display for Transport {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Tcp => "TCP",
            Self::Udp(_) => "UDP",
        })
    }
}
