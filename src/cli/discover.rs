use std::net::Ipv4Addr;
use std::ops::RangeInclusive;
use std::time::Duration;

use super::values::{Arguments, parse_value, parse_within};

pub const DEFAULT_DISCOVERY_PORT: u16 = 5211;
const DEFAULT_TIMEOUT_SECS: u64 = 2;
const TIMEOUT_LIMITS_SECS: RangeInclusive<u64> = 1..=30;

#[derive(Debug, PartialEq, Eq)]
pub struct DiscoverOptions {
    pub address: Ipv4Addr,
    pub port: u16,
    pub timeout: Duration,
}

pub fn parse(mut rest: Arguments) -> Result<DiscoverOptions, String> {
    let mut options = DiscoverOptions {
        address: Ipv4Addr::BROADCAST,
        port: DEFAULT_DISCOVERY_PORT,
        timeout: Duration::from_secs(DEFAULT_TIMEOUT_SECS),
    };
    while let Some(argument) = rest.next() {
        match argument.as_str() {
            "--address" => options.address = parse_value(&argument, rest.next())?,
            "--discovery-port" => {
                options.port = parse_within(&argument, rest.next(), 1..=u16::MAX)?;
            }
            "--timeout" => {
                let seconds = parse_within(&argument, rest.next(), TIMEOUT_LIMITS_SECS)?;
                options.timeout = Duration::from_secs(seconds);
            }
            _ => return Err(format!("unexpected argument {argument:?}")),
        }
    }
    Ok(options)
}
