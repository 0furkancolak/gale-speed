//! Command line parsing.

use std::ffi::OsString;
use std::net::{IpAddr, Ipv4Addr};
use std::ops::RangeInclusive;
use std::path::PathBuf;
use std::time::Duration;

pub use discover::DiscoverOptions;
pub use ping::PingOptions;
pub use plan::{DirectionChoice, TestPlan};
pub use records::{Comparison, HistoryOptions, MonitorOptions};
pub use target::Target;

use discover::DEFAULT_DISCOVERY_PORT;
use plan::PlanFlags;
use target::TargetFlags;
use values::{Arguments, parse_value, parse_within, required};

mod discover;
mod ping;
mod plan;
mod records;
mod target;
#[cfg(test)]
mod tests;
mod values;

pub const USAGE: &str = include_str!("cli/usage.txt");
pub const VERSION: &str = concat!(env!("CARGO_PKG_NAME"), " ", env!("CARGO_PKG_VERSION"));

const DEFAULT_PORT: u16 = 5210;
const DEFAULT_DURATION_SECS: u16 = 10;
const DEFAULT_MAX_WAIT_SECS: u64 = 60;
const MAX_WAIT_LIMITS_SECS: RangeInclusive<u64> = 0..=3600;
/// The longest valid test with the longest omitted time.
const LONGEST_TEST_SECS: u64 = 360;

#[derive(Debug, PartialEq, Eq)]
pub enum Command {
    Help,
    Version,
    Server(ServerOptions),
    Client(ClientOptions),
    Ping(PingOptions),
    PathMtu(Target),
    Discover(DiscoverOptions),
    Completions(Shell),
    Monitor(MonitorOptions),
    History(HistoryOptions),
    Compare(Comparison),
}

#[derive(Debug, PartialEq, Eq)]
pub struct ServerOptions {
    pub bind: IpAddr,
    pub port: u16,
    pub key_file: Option<PathBuf>,
    /// How long a client may wait for its turn.
    pub max_wait: Duration,
    /// Longest test, with omitted time, that a client may ask for.
    pub max_duration: Duration,
    /// Where to answer `discover`. Nobody is answered without it.
    pub discovery_port: Option<u16>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shell {
    Bash,
    Zsh,
    Fish,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClientOptions {
    pub target: Target,
    pub plan: TestPlan,
    pub output: OutputFormat,
    pub storage: Storage,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Storage {
    Discard,
    /// Keep the result for `history` and `compare`.
    Save,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OutputFormat {
    /// The live screen where there is a terminal for it, otherwise lines.
    Automatic,
    Lines,
    Json,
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
        Some("ping") => ping::parse(remaining).map(Command::Ping),
        Some("monitor") => records::parse_monitor(remaining).map(Command::Monitor),
        Some("history") => records::parse_history(remaining).map(Command::History),
        Some("compare") => records::parse_comparison(remaining).map(Command::Compare),
        Some("discover") => discover::parse(remaining).map(Command::Discover),
        Some("completions") => parse_shell(remaining).map(Command::Completions),
        Some("mtu") => parse_target(remaining).map(Command::PathMtu),
        Some(other) => Err(format!("unknown command {other:?}")),
        None => Err("a command is required".to_owned()),
    }
}

impl Default for ServerOptions {
    fn default() -> Self {
        Self {
            bind: Ipv4Addr::LOCALHOST.into(),
            port: DEFAULT_PORT,
            key_file: None,
            max_wait: Duration::from_secs(DEFAULT_MAX_WAIT_SECS),
            max_duration: Duration::from_secs(LONGEST_TEST_SECS),
            discovery_port: None,
        }
    }
}

fn parse_server(mut rest: Arguments) -> Result<ServerOptions, String> {
    let mut options = ServerOptions::default();
    let mut discovery_port = None;
    let mut is_discoverable = false;
    while let Some(name) = rest.next() {
        match name.as_str() {
            "--bind" => options.bind = parse_value(&name, rest.next())?,
            "--port" => options.port = parse_value(&name, rest.next())?,
            "--key-file" => options.key_file = Some(required(&name, rest.next())?.into()),
            "--discoverable" => is_discoverable = true,
            "--discovery-port" => discovery_port = Some(parse_value(&name, rest.next())?),
            "--max-wait" => options.max_wait = parse_seconds(&name, rest.next(), MAX_WAIT_LIMITS_SECS)?,
            "--max-duration" => {
                options.max_duration = parse_seconds(&name, rest.next(), 1..=LONGEST_TEST_SECS)?;
            }
            _ => return Err(format!("unknown server option {name:?}")),
        }
    }
    if discovery_port.is_some() && !is_discoverable {
        return Err("--discovery-port needs --discoverable".to_owned());
    }
    options.discovery_port = is_discoverable.then(|| discovery_port.unwrap_or(DEFAULT_DISCOVERY_PORT));
    Ok(options)
}

fn parse_client(mut rest: Arguments) -> Result<ClientOptions, String> {
    let mut plan = PlanFlags::new();
    let mut target = TargetFlags::new();
    let mut output = OutputFormat::Automatic;
    let mut storage = Storage::Discard;
    while let Some(argument) = rest.next() {
        match argument.as_str() {
            "--save" => storage = Storage::Save,
            "--plain" => output = OutputFormat::Lines,
            "--json" => output = OutputFormat::Json,
            _ if plan.accept(&argument, &mut rest)? => {}
            _ => target.accept(argument, &mut rest)?,
        }
    }
    Ok(ClientOptions { target: target.finish()?, plan: plan.finish(DEFAULT_DURATION_SECS)?, output, storage })
}

fn parse_target(mut rest: Arguments) -> Result<Target, String> {
    let mut target = TargetFlags::new();
    while let Some(argument) = rest.next() {
        target.accept(argument, &mut rest)?;
    }
    target.finish()
}

fn parse_shell(mut rest: Arguments) -> Result<Shell, String> {
    match (rest.next().as_deref(), rest.next()) {
        (Some("bash"), None) => Ok(Shell::Bash),
        (Some("zsh"), None) => Ok(Shell::Zsh),
        (Some("fish"), None) => Ok(Shell::Fish),
        _ => Err("completions needs one of bash, zsh and fish".to_owned()),
    }
}

fn parse_seconds(name: &str, value: Option<String>, limits: RangeInclusive<u64>) -> Result<Duration, String> {
    parse_within(name, value, limits).map(Duration::from_secs)
}
