use std::fmt;
use std::io;

use crate::protocol::Rejection;

pub type Result<T> = std::result::Result<T, Error>;

#[derive(Debug)]
pub enum Error {
    /// The peer did not do what the named step expects in time.
    Timeout(&'static str),
    /// The peer went away before the test was complete.
    Disconnected,
    /// The peer sent bytes that do not follow the protocol.
    InvalidMessage(&'static str),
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
            Self::Rejected(rejection) => write!(f, "the server refused the test: {rejection}"),
            Self::Resolve { host, source } => write!(f, "cannot resolve {host}: {source}"),
            Self::Connect { host, source } => write!(f, "cannot connect to {host}: {source}"),
            Self::Listen(source) => write!(f, "cannot listen: {source}"),
            Self::Output(source) => write!(f, "cannot write output: {source}"),
            Self::Network(source) => write!(f, "network error: {source}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(source: io::Error) -> Self {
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
