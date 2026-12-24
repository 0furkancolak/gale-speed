//! Command line parsing.

use std::ffi::OsString;
use std::net::{IpAddr, Ipv4Addr};

use crate::settings::{Direction, TestSettings, Transport, UdpSettings};

#[cfg(test)]
mod tests;

pub const USAGE: &str = "\
Usage:
  gale-speed --version
  gale-speed server [--bind ADDRESS] [--port PORT]
  gale-speed client HOST [--port PORT] [--direction upload|download|both]
                   [--duration SECONDS] [--udp [--rate RATE] [--payload BYTES]]

Server options:
  --bind ADDRESS       address to listen on (default 127.0.0.1, all: 0.0.0.0)
  --port PORT          TCP and UDP port (default 5210, 0 picks a free one)

Client options:
  --port PORT          port of the server (default 5210)
  --direction WAY      upload, download or both, one after the other (default both)
  --duration SECONDS   length of each test, 1 to 300 (default 10)
  --udp                measure UDP loss, reordering and jitter instead of TCP speed
  --rate RATE          UDP target in bits per second, such as 500K, 20M, 1G (default 10M)
  --payload BYTES      UDP payload size, 64 to 8972 (default 1200)";

pub const VERSION: &str = concat!(env!("CARGO_PKG_NAME"), " ", env!("CARGO_PKG_VERSION"));

const DEFAULT_PORT: u16 = 5210;
const DEFAULT_DURATION_SECS: u16 = 10;
const DEFAULT_RATE_BPS: u64 = 10_000_000;
/// Fits the smallest MTU that IPv6 guarantees, so packets are not fragmented.
const DEFAULT_PAYLOAD_BYTES: u16 = 1200;

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Help,
    Version,
    Server(ServerOptions),
    Client(ClientOptions),
}

#[derive(Debug, PartialEq, Eq)]
pub struct ServerOptions {
    pub bind: IpAddr,
    pub port: u16,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ClientOptions {
    pub host: String,
    pub port: u16,
    pub direction: DirectionChoice,
    pub duration_secs: u16,
    pub transport: Transport,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DirectionChoice {
    Upload,
    Download,
    Both,
}

impl DirectionChoice {
    pub fn directions(self) -> &'static [Direction] {
        match self {
            Self::Upload => &[Direction::Upload],
            Self::Download => &[Direction::Download],
            Self::Both => &[Direction::Upload, Direction::Download],
        }
    }
}

pub fn parse(arguments: impl Iterator<Item = OsString>) -> Result<Command, String> {
    let arguments = arguments
        .map(OsString::into_string)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| "arguments must be valid UTF-8".to_owned())?;
    if arguments.iter().any(|a| a == "--help" || a == "-h") {
        return Ok(Command::Help);
    }
    let mut remaining = arguments.into_iter();
    match remaining.next().as_deref() {
        Some("--version" | "-V") => Ok(Command::Version),
        Some("server") => parse_server(remaining).map(Command::Server),
        Some("client") => parse_client(remaining).map(Command::Client),
        Some(other) => Err(format!("unknown command {other:?}")),
        None => Err("a command is required".to_owned()),
    }
}

fn parse_server(mut arguments: impl Iterator<Item = String>) -> Result<ServerOptions, String> {
    let mut options = ServerOptions { bind: Ipv4Addr::LOCALHOST.into(), port: DEFAULT_PORT };
    while let Some(name) = arguments.next() {
        match name.as_str() {
            "--bind" => options.bind = parse_value(&name, arguments.next())?,
            "--port" => options.port = parse_value(&name, arguments.next())?,
            _ => return Err(format!("unknown server option {name:?}")),
        }
    }
    Ok(options)
}

fn parse_client(mut arguments: impl Iterator<Item = String>) -> Result<ClientOptions, String> {
    let mut host = None;
    let mut port = DEFAULT_PORT;
    let mut direction = DirectionChoice::Both;
    let mut duration_secs = DEFAULT_DURATION_SECS;
    let mut uses_udp = false;
    let mut rate_bps = None;
    let mut payload_bytes = None;
    while let Some(argument) = arguments.next() {
        match argument.as_str() {
            "--port" => port = parse_value(&argument, arguments.next())?,
            "--direction" => direction = parse_direction(arguments.next())?,
            "--duration" => duration_secs = parse_value(&argument, arguments.next())?,
            "--udp" => uses_udp = true,
            "--rate" => rate_bps = Some(parse_rate(arguments.next())?),
            "--payload" => payload_bytes = Some(parse_value(&argument, arguments.next())?),
            _ if argument.starts_with('-') => {
                return Err(format!("unknown client option {argument:?}"));
            }
            _ if host.is_some() => return Err(format!("unexpected argument {argument:?}")),
            _ => host = Some(argument),
        }
    }
    if port == 0 {
        return Err("--port must not be 0 for a client".to_owned());
    }
    let options = ClientOptions {
        host: host.ok_or("the client needs a host")?,
        port,
        direction,
        duration_secs,
        transport: choose_transport(uses_udp, rate_bps, payload_bytes)?,
    };
    validate_limits(&options)?;
    Ok(options)
}

fn choose_transport(
    uses_udp: bool,
    rate_bps: Option<u64>,
    payload_bytes: Option<u16>,
) -> Result<Transport, String> {
    if uses_udp {
        return Ok(Transport::Udp(UdpSettings {
            rate_bps: rate_bps.unwrap_or(DEFAULT_RATE_BPS),
            payload_bytes: payload_bytes.unwrap_or(DEFAULT_PAYLOAD_BYTES),
        }));
    }
    if rate_bps.is_some() || payload_bytes.is_some() {
        return Err("--rate and --payload need --udp".to_owned());
    }
    Ok(Transport::Tcp)
}

fn validate_limits(options: &ClientOptions) -> Result<(), String> {
    let settings = TestSettings {
        transport: options.transport,
        direction: Direction::Upload,
        duration_secs: options.duration_secs,
    };
    settings.validate().map_err(str::to_owned)
}

fn required(name: &str, value: Option<String>) -> Result<String, String> {
    value.ok_or_else(|| format!("{name} needs a value"))
}

fn parse_value<T: std::str::FromStr>(name: &str, value: Option<String>) -> Result<T, String> {
    let text = required(name, value)?;
    text.parse().map_err(|_| format!("invalid value {text:?} for {name}"))
}

fn parse_direction(value: Option<String>) -> Result<DirectionChoice, String> {
    let text = required("--direction", value)?;
    match text.as_str() {
        "upload" => Ok(DirectionChoice::Upload),
        "download" => Ok(DirectionChoice::Download),
        "both" => Ok(DirectionChoice::Both),
        _ => Err(format!("invalid value {text:?} for --direction")),
    }
}

/// Reads whole numbers with an optional decimal suffix: K, M or G.
fn parse_rate(value: Option<String>) -> Result<u64, String> {
    let text = required("--rate", value)?;
    let (digits, multiplier) = match text.to_ascii_uppercase().chars().last() {
        Some('K') => (&text[..text.len() - 1], 1_000),
        Some('M') => (&text[..text.len() - 1], 1_000_000),
        Some('G') => (&text[..text.len() - 1], 1_000_000_000),
        _ => (text.as_str(), 1),
    };
    digits.parse::<u64>().ok().and_then(|number| number.checked_mul(multiplier)).ok_or_else(|| {
        format!("invalid value {text:?} for --rate: use a whole number with K, M or G, such as 1500K")
    })
}
