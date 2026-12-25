use std::ops::RangeInclusive;
use std::time::Duration;

use super::target::{Target, TargetFlags};
use super::values::{Arguments, parse_within};
use crate::settings::DURATION_LIMITS_SECS;

const COUNT_LIMITS: RangeInclusive<u16> = 1..=3000;
const INTERVAL_LIMITS_MS: RangeInclusive<u64> = 10..=10_000;
const DEFAULT_COUNT: u16 = 10;
const DEFAULT_INTERVAL_MS: u64 = 200;

#[derive(Debug, PartialEq, Eq)]
pub struct PingOptions {
    pub target: Target,
    pub count: u16,
    pub interval: Duration,
}

impl PingOptions {
    /// Whole seconds that all pings need, at least one.
    pub fn duration_secs(&self) -> u16 {
        let millis = self.interval.as_millis() * u128::from(self.count);
        u16::try_from(millis.div_ceil(1000)).unwrap_or(u16::MAX)
    }
}

pub fn parse(mut rest: Arguments) -> Result<PingOptions, String> {
    let mut target = TargetFlags::new();
    let mut count = DEFAULT_COUNT;
    let mut interval_ms = DEFAULT_INTERVAL_MS;
    while let Some(argument) = rest.next() {
        match argument.as_str() {
            "--count" => count = parse_within(&argument, rest.next(), COUNT_LIMITS)?,
            "--interval" => interval_ms = parse_within(&argument, rest.next(), INTERVAL_LIMITS_MS)?,
            _ => target.accept(argument, &mut rest)?,
        }
    }
    let options =
        PingOptions { target: target.finish()?, count, interval: Duration::from_millis(interval_ms) };
    if options.duration_secs() > *DURATION_LIMITS_SECS.end() {
        return Err("--count times --interval must not exceed 300 seconds".to_owned());
    }
    Ok(options)
}
