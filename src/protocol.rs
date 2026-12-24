//! Fixed-size messages exchanged between client and server.
//!
//! Every connection starts with an [`Opening`], which either asks for a test or adds a TCP
//! data stream to a running one. The connection that asked for the test then carries
//! [`Message`]s until the end.
//!
//! Every field is big-endian. Fixed sizes mean a peer can never make the other side
//! allocate or wait for an amount of data it chooses.

use std::fmt;

use crate::error::{Error, Result};
use crate::settings::{Direction, TestSettings, Traffic, Transport, UdpSettings};

pub use message::{AbortReason, MESSAGE_LENGTH, Message, UdpReport};

mod message;
#[cfg(test)]
mod tests;

const MAGIC: [u8; 4] = *b"GALE";
const VERSION: u8 = 2;

/// Version 1 used the same length, so programs of both versions read a whole opening from
/// each other and can answer that the versions differ.
pub const OPENING_LENGTH: usize = 19;
pub const RESPONSE_LENGTH: usize = 14;

/// The rate has 48 bits to stay within `OPENING_LENGTH`.
const RATE_LENGTH: usize = 6;

mod code {
    pub const TCP_TEST: u8 = 1;
    pub const UDP_TEST: u8 = 2;
    pub const JOIN: u8 = 3;
    pub const UPLOAD: u8 = 1;
    pub const DOWNLOAD: u8 = 2;
    pub const BOTH_WAYS: u8 = 3;
    pub const ACCEPTED: u8 = 0;
    pub const BUSY: u8 = 1;
    pub const INVALID_REQUEST: u8 = 2;
    pub const UNSUPPORTED_VERSION: u8 = 3;
    pub const UDP_UNAVAILABLE: u8 = 4;
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opening {
    Test(TestSettings),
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
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Response {
    /// Carries the token that joining streams and UDP datagrams of this test must repeat.
    Accepted {
        token: u64,
    },
    Rejected(Rejection),
}

pub fn encode_request(settings: &TestSettings) -> Vec<u8> {
    let no_udp = UdpSettings { rate_bps: 0, payload_bytes: 0 };
    let (purpose, udp) = match settings.transport {
        Transport::Tcp => (code::TCP_TEST, no_udp),
        Transport::Udp(udp) => (code::UDP_TEST, udp),
    };
    let traffic = match settings.traffic {
        Traffic::OneWay(direction) => encode_direction(direction),
        Traffic::BothWays => code::BOTH_WAYS,
    };
    let mut message = start_opening(purpose);
    message.push(traffic);
    message.extend(settings.duration_secs.to_be_bytes());
    message.extend([settings.omit_secs, settings.parallel]);
    message.extend(&udp.rate_bps.to_be_bytes()[size_of::<u64>() - RATE_LENGTH..]);
    message.extend(udp.payload_bytes.to_be_bytes());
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
    let opening = decode_purpose(&mut fields).map_err(|_| Rejection::InvalidRequest)?;
    if let Opening::Test(settings) = opening {
        settings.validate().map_err(|_| Rejection::InvalidRequest)?;
    }
    Ok(opening)
}

fn decode_purpose(fields: &mut Fields) -> std::result::Result<Opening, Malformed> {
    match fields.u8()? {
        code::JOIN => {
            let token = fields.u64()?;
            let direction = decode_direction(fields.u8()?)?;
            Ok(Opening::Join(Join { token, direction, index: fields.u8()? }))
        }
        code::TCP_TEST => decode_settings(fields, |_| Transport::Tcp),
        code::UDP_TEST => decode_settings(fields, Transport::Udp),
        _ => Err(Malformed),
    }
}

fn decode_settings(
    fields: &mut Fields,
    choose_transport: impl FnOnce(UdpSettings) -> Transport,
) -> std::result::Result<Opening, Malformed> {
    let traffic = match fields.u8()? {
        code::BOTH_WAYS => Traffic::BothWays,
        one_way => Traffic::OneWay(decode_direction(one_way)?),
    };
    let duration_secs = fields.u16()?;
    let omit_secs = fields.u8()?;
    let parallel = fields.u8()?;
    let rate: [u8; RATE_LENGTH] = fields.array()?;
    let rate_bps = rate.iter().fold(0, |value, byte| value << 8 | u64::from(*byte));
    let transport = choose_transport(UdpSettings { rate_bps, payload_bytes: fields.u16()? });
    Ok(Opening::Test(TestSettings { transport, traffic, duration_secs, omit_secs, parallel }))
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
    let (status, token) = match response {
        Response::Accepted { token } => (code::ACCEPTED, token),
        Response::Rejected(rejection) => (rejection.code(), 0),
    };
    let mut message = Vec::with_capacity(RESPONSE_LENGTH);
    message.extend(MAGIC);
    message.extend([VERSION, status]);
    message.extend(token.to_be_bytes());
    message
}

pub fn decode_response(message: &[u8; RESPONSE_LENGTH]) -> Result<Response> {
    let mut fields = Fields(message);
    if fields.array() != Ok(MAGIC) {
        return Err(Error::InvalidMessage("this is not a gale-speed server"));
    }
    // A server of another version still explains itself through the status field.
    let _version = fields.u8()?;
    let response = match fields.u8()? {
        code::ACCEPTED => Response::Accepted { token: fields.u64()? },
        code::BUSY => Response::Rejected(Rejection::Busy),
        code::INVALID_REQUEST => Response::Rejected(Rejection::InvalidRequest),
        code::UNSUPPORTED_VERSION => Response::Rejected(Rejection::UnsupportedVersion),
        code::UDP_UNAVAILABLE => Response::Rejected(Rejection::UdpUnavailable),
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
        }
    }
}

impl fmt::Display for Rejection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Busy => "it is busy with another test",
            Self::InvalidRequest => "the request is invalid",
            Self::UnsupportedVersion => {
                "client and server versions differ, use the same version on both sides"
            }
            Self::UdpUnavailable => "its UDP port is unavailable",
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

    pub fn u64(&mut self) -> std::result::Result<u64, Malformed> {
        self.array().map(u64::from_be_bytes)
    }
}
