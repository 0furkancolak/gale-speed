//! Options that say what to measure.

use super::values::{Arguments, parse_scaled, parse_value, required};
use crate::settings::{
    DURATION_LIMITS_SECS, Direction, TcpSettings, TestSettings, Traffic, Transport, UdpSettings,
};

const DEFAULT_RATE_BPS: u64 = 10_000_000;
/// Fits the smallest MTU that IPv6 guarantees, so packets are not fragmented.
const DEFAULT_PAYLOAD_BYTES: u16 = 1200;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectionChoice {
    /// One test per direction.
    Each,
    Upload,
    Download,
    Both,
}

/// What to run: one test, or one per direction.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TestPlan {
    pub direction: DirectionChoice,
    pub duration_secs: u16,
    pub omit_secs: u8,
    pub parallel: u8,
    pub transport: Transport,
}

impl TestPlan {
    pub fn settings(&self, traffic: Traffic) -> TestSettings {
        TestSettings {
            transport: self.transport,
            traffic,
            duration_secs: self.duration_secs,
            omit_secs: self.omit_secs,
            parallel: self.parallel,
        }
    }
}

impl DirectionChoice {
    /// The tests to run one after the other.
    pub fn tests(self) -> &'static [Traffic] {
        const UPLOAD: Traffic = Traffic::OneWay(Direction::Upload);
        const DOWNLOAD: Traffic = Traffic::OneWay(Direction::Download);
        match self {
            Self::Each => &[UPLOAD, DOWNLOAD],
            Self::Upload => &[UPLOAD],
            Self::Download => &[DOWNLOAD],
            Self::Both => &[Traffic::BothWays],
        }
    }
}

pub struct PlanFlags {
    direction: DirectionChoice,
    duration_secs: Option<u16>,
    omit_secs: u8,
    parallel: u8,
    uses_udp: bool,
    rate_bps: Option<u64>,
    buffer_bytes: Option<u64>,
    amount_bytes: Option<u64>,
    payload_bytes: Option<u16>,
}

impl PlanFlags {
    pub fn new() -> Self {
        Self {
            direction: DirectionChoice::Each,
            duration_secs: None,
            omit_secs: 0,
            parallel: 1,
            uses_udp: false,
            rate_bps: None,
            buffer_bytes: None,
            amount_bytes: None,
            payload_bytes: None,
        }
    }

    /// Returns `false` for an option of another group.
    pub fn accept(&mut self, name: &str, rest: &mut Arguments) -> Result<bool, String> {
        match name {
            "--direction" => self.direction = parse_direction(rest.next())?,
            "--duration" | "--time" => self.duration_secs = Some(parse_value(name, rest.next())?),
            "--omit" => self.omit_secs = parse_value(name, rest.next())?,
            "--parallel" => self.parallel = parse_value(name, rest.next())?,
            "--udp" => self.uses_udp = true,
            "--rate" => self.rate_bps = Some(parse_scaled(name, rest.next())?),
            "--buffer" => self.buffer_bytes = Some(parse_scaled(name, rest.next())?),
            "--bytes" => self.amount_bytes = Some(parse_scaled(name, rest.next())?),
            "--payload" => self.payload_bytes = Some(parse_value(name, rest.next())?),
            _ => return Ok(false),
        }
        Ok(true)
    }

    pub fn finish(self, default_duration_secs: u16) -> Result<TestPlan, String> {
        let plan = TestPlan {
            direction: self.direction,
            duration_secs: self.duration_secs.unwrap_or(match self.amount_bytes {
                Some(_) => *DURATION_LIMITS_SECS.end(),
                None => default_duration_secs,
            }),
            omit_secs: self.omit_secs,
            parallel: self.parallel,
            transport: self.transport()?,
        };
        plan.settings(Traffic::BothWays).validate()?;
        Ok(plan)
    }

    fn transport(&self) -> Result<Transport, String> {
        if self.uses_udp {
            if self.buffer_bytes.is_some() || self.amount_bytes.is_some() {
                return Err("--buffer and --bytes are only available for TCP".to_owned());
            }
            return Ok(Transport::Udp(UdpSettings {
                rate_bps: self.rate_bps.unwrap_or(DEFAULT_RATE_BPS),
                payload_bytes: self.payload_bytes.unwrap_or(DEFAULT_PAYLOAD_BYTES),
            }));
        }
        if self.payload_bytes.is_some() {
            return Err("--payload needs --udp".to_owned());
        }
        let buffer_bytes = self.buffer_bytes.map(|bytes| u32::try_from(bytes).unwrap_or(u32::MAX));
        Ok(Transport::Tcp(TcpSettings {
            rate_bps: self.rate_bps,
            buffer_bytes,
            amount_bytes: self.amount_bytes,
        }))
    }
}

fn parse_direction(value: Option<String>) -> Result<DirectionChoice, String> {
    let text = required("--direction", value)?;
    match text.as_str() {
        "each" => Ok(DirectionChoice::Each),
        "upload" => Ok(DirectionChoice::Upload),
        "download" => Ok(DirectionChoice::Download),
        "both" => Ok(DirectionChoice::Both),
        _ => Err(format!("invalid value {text:?} for --direction")),
    }
}
