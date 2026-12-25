//! Fixed-size messages exchanged between client and server.
//!
//! Every connection starts with an [`Opening`], which either asks for a test or adds a TCP
//! data stream to a running one. For a test the server answers [`Response::Welcome`] and a
//! nonce, the client sends its request with a nonce and a proof that it knows the key, and
//! the server accepts, rejects or tells the place in the queue. After that the connection
//! carries [`Message`]s until the end.
//!
//! Every field is big-endian. Fixed sizes mean a peer can never make the other side
//! allocate or wait for an amount of data it chooses.

use std::fmt;

use crate::error::{Error, Result};
use crate::settings::Direction;

pub use message::{AbortReason, MESSAGE_LENGTH, Message, SenderStats, TcpReport, UdpReport};
pub use purpose::Purpose;
pub(crate) use request::decode_request;
pub use request::{REQUEST_LENGTH, encode_request};

mod message;
mod purpose;
mod request;
#[cfg(test)]
mod tests;

const MAGIC: [u8; 4] = *b"GALE";
pub const VERSION: u8 = 3;

/// All versions use the same lengths here, so programs of any two versions read a whole
/// opening from each other and can answer that the versions differ.
pub const OPENING_LENGTH: usize = 19;
pub const RESPONSE_LENGTH: usize = 14;

pub const NONCE_LENGTH: usize = 32;

mod code {
    pub const TEST: u8 = 1;
    pub const JOIN: u8 = 3;
    pub const UPLOAD: u8 = 1;
    pub const DOWNLOAD: u8 = 2;
    pub const ACCEPTED: u8 = 0;
    pub const BUSY: u8 = 1;
    pub const INVALID_REQUEST: u8 = 2;
    pub const UNSUPPORTED_VERSION: u8 = 3;
    pub const UDP_UNAVAILABLE: u8 = 4;
    pub const WRONG_KEY: u8 = 5;
    pub const TOO_LONG: u8 = 6;
    pub const WELCOME: u8 = 7;
    pub const WELCOME_WITH_KEY: u8 = 8;
    pub const QUEUED: u8 = 9;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opening {
    Test,
    /// Adds the TCP stream to the test that was accepted with this token.
    Join(Join),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Join {
    pub token: u64,
    pub direction: Direction,
    pub index: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rejection {
    Busy,
    InvalidRequest,
    UnsupportedVersion,
    UdpUnavailable,
    WrongKey,
    /// The server allows at most this many seconds.
    TooLong(u64),
}

/// Whether a server lets everybody in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Access {
    Open,
    KeyRequired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Response {
    /// The server's nonce follows.
    Welcome(Access),
    /// Another test is running. One is the next place to be served.
    Queued {
        position: u64,
    },
    /// The server's proof follows. Carries the token that joining streams and UDP datagrams of this test must repeat.
    Accepted {
        token: u64,
    },
    Rejected(Rejection),
}

pub fn encode_test_opening() -> Vec<u8> {
    let mut message = start_opening(code::TEST);
    message.resize(OPENING_LENGTH, 0);
    message
}

pub fn encode_join(join: &Join) -> Vec<u8> {
    let mut message = start_opening(code::JOIN);
    message.extend(join.token.to_be_bytes());
    message.extend([encode_direction(join.direction), join.index]);
    message.resize(OPENING_LENGTH, 0);
    message
}

fn start_opening(purpose: u8) -> Vec<u8> {
    let mut message = Vec::with_capacity(OPENING_LENGTH);
    message.extend(MAGIC);
    message.extend([VERSION, purpose]);
    message
}

pub fn decode_opening(message: &[u8]) -> std::result::Result<Opening, Rejection> {
    let mut fields = Fields(message);
    if fields.array() != Ok(MAGIC) {
        return Err(Rejection::InvalidRequest);
    }
    if fields.u8() != Ok(VERSION) {
        return Err(Rejection::UnsupportedVersion);
    }
    decode_purpose(&mut fields).map_err(|_| Rejection::InvalidRequest)
}

fn decode_purpose(fields: &mut Fields) -> std::result::Result<Opening, Malformed> {
    match fields.u8()? {
        code::JOIN => {
            let token = fields.u64()?;
            let direction = decode_direction(fields.u8()?)?;
            Ok(Opening::Join(Join { token, direction, index: fields.u8()? }))
        }
        code::TEST => Ok(Opening::Test),
        _ => Err(Malformed),
    }
}

fn encode_direction(direction: Direction) -> u8 {
    match direction {
        Direction::Upload => code::UPLOAD,
        Direction::Download => code::DOWNLOAD,
    }
}

fn decode_direction(byte: u8) -> std::result::Result<Direction, Malformed> {
    match byte {
        code::UPLOAD => Ok(Direction::Upload),
        code::DOWNLOAD => Ok(Direction::Download),
        _ => Err(Malformed),
    }
}

pub fn encode_response(response: Response) -> Vec<u8> {
    let (status, value) = match response {
        Response::Welcome(Access::Open) => (code::WELCOME, 0),
        Response::Welcome(Access::KeyRequired) => (code::WELCOME_WITH_KEY, 0),
        Response::Queued { position } => (code::QUEUED, position),
        Response::Accepted { token } => (code::ACCEPTED, token),
        Response::Rejected(Rejection::TooLong(limit_secs)) => (code::TOO_LONG, limit_secs),
        Response::Rejected(rejection) => (rejection.code(), 0),
    };
    let mut message = Vec::with_capacity(RESPONSE_LENGTH);
    message.extend(MAGIC);
    message.extend([VERSION, status]);
    message.extend(value.to_be_bytes());
    message
}

pub fn decode_response(message: &[u8; RESPONSE_LENGTH]) -> Result<Response> {
    let mut fields = Fields(message);
    if fields.array() != Ok(MAGIC) {
        return Err(Error::InvalidMessage("this is not a gale-speed server"));
    }
    // A server of another version still explains itself through the status field.
    let _version = fields.u8()?;
    let status = fields.u8()?;
    let value = fields.u64()?;
    let response = match status {
        code::WELCOME => Response::Welcome(Access::Open),
        code::WELCOME_WITH_KEY => Response::Welcome(Access::KeyRequired),
        code::QUEUED => Response::Queued { position: value },
        code::ACCEPTED => Response::Accepted { token: value },
        code::BUSY => Response::Rejected(Rejection::Busy),
        code::INVALID_REQUEST => Response::Rejected(Rejection::InvalidRequest),
        code::UNSUPPORTED_VERSION => Response::Rejected(Rejection::UnsupportedVersion),
        code::UDP_UNAVAILABLE => Response::Rejected(Rejection::UdpUnavailable),
        code::WRONG_KEY => Response::Rejected(Rejection::WrongKey),
        code::TOO_LONG => Response::Rejected(Rejection::TooLong(value)),
        _ => return Err(Error::InvalidMessage("unknown handshake status")),
    };
    Ok(response)
}

impl Rejection {
    fn code(self) -> u8 {
        match self {
            Self::Busy => code::BUSY,
            Self::InvalidRequest => code::INVALID_REQUEST,
            Self::UnsupportedVersion => code::UNSUPPORTED_VERSION,
            Self::UdpUnavailable => code::UDP_UNAVAILABLE,
            Self::WrongKey => code::WRONG_KEY,
            Self::TooLong(_) => code::TOO_LONG,
        }
    }
}

impl fmt::Display for Rejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Self::TooLong(limit_secs) = self {
            return write!(f, "its limit is {limit_secs} seconds per test, omitted time included");
        }
        f.write_str(match self {
            Self::Busy => "it is busy with another test",
            Self::InvalidRequest => "the request is invalid",
            Self::UnsupportedVersion => {
                "client and server versions differ, use the same version on both sides"
            }
            Self::UdpUnavailable => "its UDP port is unavailable",
            Self::WrongKey => "it needs a key, and none or a wrong one was given",
            Self::TooLong(_) => "the test is too long",
        })
    }
}

/// The message is too short or holds an unknown code.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Malformed;

impl From<Malformed> for Error {
    fn from(_: Malformed) -> Self {
        Self::InvalidMessage("malformed fields")
    }
}

/// Takes fields one after another from the front of a message.
pub(crate) struct Fields<'a>(pub &'a [u8]);

impl Fields<'_> {
    pub fn array<const N: usize>(&mut self) -> std::result::Result<[u8; N], Malformed> {
        let (field, rest) = self.0.split_first_chunk().ok_or(Malformed)?;
        self.0 = rest;
        Ok(*field)
    }

    pub fn u8(&mut self) -> std::result::Result<u8, Malformed> {
        self.array().map(u8::from_be_bytes)
    }

    pub fn u16(&mut self) -> std::result::Result<u16, Malformed> {
        self.array().map(u16::from_be_bytes)
    }

    pub fn u32(&mut self) -> std::result::Result<u32, Malformed> {
        self.array().map(u32::from_be_bytes)
    }

    pub fn u64(&mut self) -> std::result::Result<u64, Malformed> {
        self.array().map(u64::from_be_bytes)
    }
}
