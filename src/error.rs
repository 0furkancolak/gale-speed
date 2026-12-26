use std::fmt;
use std::io;
use std::path::PathBuf;

use crate::protocol::{AbortReason, Rejection};

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
pub enum Error {
    /// The peer did not do what the named step expects in time.
    Timeout(&'static str),
    /// The peer went away before the test was complete.
    Disconnected,
    /// The peer sent bytes that do not follow the protocol.
    InvalidMessage(&'static str),
    /// No UDP packet of the client reached the server.
    NoHello,
    /// Nothing moved for too long, although both sides are still connected.
    Stalled,
    /// The other side ended the test and said why.
    Aborted(AbortReason),
    /// The user has seen enough.
    Cancelled,
    /// The server refused to run the test.
    Rejected(Rejection),
    Resolve {
        host: String,
        source: io::Error,
    },
    Connect {
        host: String,
        source: io::Error,
    },
    Listen(io::Error),
    /// The shared key cannot be used.
    Key(String),
    /// The server does not ask for the key that the user gave.
    OpenServer,
    /// The server asks for a key but does not know it itself.
    UnprovenServer,
    /// Broadcasts cannot reach the chosen address.
    NotDiscoverable,
    /// No server answered the broadcast.
    NothingFound,
    /// The operating system gave no random numbers.
    Randomness,
    File {
        path: PathBuf,
        source: io::Error,
    },
    /// The system names no place for the user's data.
    NoDataDirectory,
    NoSuchResult(String),
    /// Writing results for the user failed.
    Output(io::Error),
    Network(io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Timeout(step) => write!(f, "timed out while {step}"),
            Self::Disconnected => write!(f, "the other side closed the connection mid-test"),
            Self::InvalidMessage(reason) => write!(f, "invalid message received: {reason}"),
            Self::NoHello => f.write_str(
                "timed out while waiting for the client's first datagram (is a firewall blocking UDP?)",
            ),
            Self::Stalled => write!(f, "{}", AbortReason::Stalled),
            Self::Aborted(reason) => write!(f, "the server ended the test: {reason}"),
            Self::Cancelled => f.write_str("stopped before the end"),
            Self::Rejected(rejection) => write!(f, "the server refused the test: {rejection}"),
            Self::Resolve { host, source } => write!(f, "cannot resolve {host}: {source}"),
            Self::Connect { host, source } => write!(f, "cannot connect to {host}: {source}"),
            Self::Key(problem) => write!(f, "cannot use the key: {problem}"),
            Self::OpenServer => f.write_str("a key was given, but this server does not ask for one"),
            Self::UnprovenServer => f.write_str("the server could not prove that it knows the key"),
            Self::NotDiscoverable => {
                f.write_str("--discoverable needs --bind 0.0.0.0 or ::, or an IPv4 loopback address")
            }
            Self::NothingFound => {
                f.write_str("no server answered (it must run with --discoverable, in the same network)")
            }
            Self::Randomness => f.write_str("the operating system gave no random numbers"),
            Self::Listen(source) => write!(f, "cannot listen: {source}"),
            Self::File { path, source } => write!(f, "{}: {source}", path.display()),
            Self::NoDataDirectory => f.write_str("no place for results is known, set GALE_SPEED_DATA_DIR"),
            Self::NoSuchResult(problem) => f.write_str(problem),
            Self::Output(source) => write!(f, "cannot write output: {source}"),
            Self::Network(source) => write!(f, "network error: {source}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(source: io::Error) -> Self {
        diagnose(&format!("{source:?} {}", std::backtrace::Backtrace::force_capture()));
        match source.kind() {
            io::ErrorKind::BrokenPipe
            | io::ErrorKind::ConnectionReset
            | io::ErrorKind::ConnectionAborted
            | io::ErrorKind::ConnectionRefused
            | io::ErrorKind::UnexpectedEof => Self::Disconnected,
            _ => Self::Network(source),
        }
    }
}

/// Temporary.
pub fn diagnose(text: &str) {
    use std::io::Write;
    if let Some(directory) = std::env::var_os("GALE_DIAGNOSE") {
        let path = std::path::Path::new(&directory).join(format!("{}.txt", std::process::id()));
        if let Ok(mut file) = std::fs::File::options().append(true).create(true).open(path) {
            let _ = writeln!(file, "{:?} {text}", std::time::SystemTime::now());
        }
    }
}
