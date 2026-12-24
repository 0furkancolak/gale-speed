//! Fixed-size messages exchanged over the TCP control connection.
//!
//! Every field is big-endian. Fixed sizes mean a peer can never make the other side
//! allocate or wait for an amount of data it chooses.

use std::fmt;
use std::time::Duration;

use crate::error::{Error, Result};
use crate::settings::{Direction, TestSettings, Transport, UdpSettings};

#[cfg(test)]
mod tests;

const MAGIC: [u8; 4] = *b"GALE";
const VERSION: u8 = 1;

pub const REQUEST_LENGTH: usize = 19;
pub const RESPONSE_LENGTH: usize = 14;
pub const TCP_REPORT_LENGTH: usize = 16;
pub const UDP_REPORT_LENGTH: usize = 48;
pub const PACKET_COUNT_LENGTH: usize = 8;

/// Sent by the server once a UDP datagram of the client has reached it.
pub const UDP_READY: [u8; 1] = [1];
/// Sent by the server instead when it gives up waiting. Without it the client could not tell
/// blocked UDP from a server that went away.
pub const UDP_NOT_RECEIVED: [u8; 1] = [2];

mod code {
    pub const TCP: u8 = 1;
    pub const UDP: u8 = 2;
    pub const UPLOAD: u8 = 1;
    pub const DOWNLOAD: u8 = 2;
    pub const ACCEPTED: u8 = 0;
    pub const BUSY: u8 = 1;
    pub const INVALID_REQUEST: u8 = 2;
    pub const UNSUPPORTED_VERSION: u8 = 3;
    pub const UDP_UNAVAILABLE: u8 = 4;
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
    /// Carries the token that every UDP datagram of this test must repeat.
    Accepted {
        token: u64,
    },
    Rejected(Rejection),
}

/// What the receiving side measured in a TCP test.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TcpReport {
    pub bytes: u64,
    pub elapsed: Duration,
}

/// What the receiving side measured in a UDP test.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UdpReport {
    pub received: u64,
    pub received_bytes: u64,
    pub lost: u64,
    pub reordered: u64,
    pub duplicates: u64,
    pub jitter: Duration,
}

pub fn encode_request(settings: &TestSettings) -> Vec<u8> {
    let (transport, udp) = match settings.transport {
        Transport::Tcp => (code::TCP, UdpSettings { rate_bps: 0, payload_bytes: 0 }),
        Transport::Udp(udp) => (code::UDP, udp),
    };
    let direction = match settings.direction {
        Direction::Upload => code::UPLOAD,
        Direction::Download => code::DOWNLOAD,
    };
    let mut message = Vec::with_capacity(REQUEST_LENGTH);
    message.extend(MAGIC);
    message.extend([VERSION, transport, direction]);
    message.extend(settings.duration_secs.to_be_bytes());
    message.extend(udp.rate_bps.to_be_bytes());
    message.extend(udp.payload_bytes.to_be_bytes());
    message
}

pub fn decode_request(message: &[u8]) -> std::result::Result<TestSettings, Rejection> {
    let mut fields = Fields(message);
    if fields.array() != Ok(MAGIC) {
        return Err(Rejection::InvalidRequest);
    }
    if fields.u8() != Ok(VERSION) {
        return Err(Rejection::UnsupportedVersion);
    }
    let settings = decode_settings(&mut fields).map_err(|_| Rejection::InvalidRequest)?;
    settings.validate().map_err(|_| Rejection::InvalidRequest)?;
    Ok(settings)
}

fn decode_settings(fields: &mut Fields) -> std::result::Result<TestSettings, Malformed> {
    let transport = fields.u8()?;
    let direction = match fields.u8()? {
        code::UPLOAD => Direction::Upload,
        code::DOWNLOAD => Direction::Download,
        _ => return Err(Malformed),
    };
    let duration_secs = fields.u16()?;
    let udp = UdpSettings { rate_bps: fields.u64()?, payload_bytes: fields.u16()? };
    let transport = match transport {
        code::TCP => Transport::Tcp,
        code::UDP => Transport::Udp(udp),
        _ => return Err(Malformed),
    };
    Ok(TestSettings { transport, direction, duration_secs })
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
            Self::UnsupportedVersion => "client and server versions differ",
            Self::UdpUnavailable => "its UDP port is unavailable",
        })
    }
}

impl TcpReport {
    pub fn encode(&self) -> Vec<u8> {
        encode_numbers(&[self.bytes, micros(self.elapsed)])
    }

    pub fn decode(message: &[u8; TCP_REPORT_LENGTH]) -> Result<Self> {
        let mut fields = Fields(message);
        let report = Self { bytes: fields.u64()?, elapsed: Duration::from_micros(fields.u64()?) };
        if report.elapsed.is_zero() {
            return Err(Error::InvalidMessage("report covers no time"));
        }
        Ok(report)
    }
}

impl UdpReport {
    pub fn sent(&self) -> u64 {
        self.received + self.lost
    }

    pub fn encode(&self) -> Vec<u8> {
        encode_numbers(&[
            self.received,
            self.received_bytes,
            self.lost,
            self.reordered,
            self.duplicates,
            micros(self.jitter),
        ])
    }

    /// `sent` is what this side really sent; a report that does not add up is refused.
    pub fn decode(message: &[u8; UDP_REPORT_LENGTH], sent: u64) -> Result<Self> {
        let mut fields = Fields(message);
        let report = Self {
            received: fields.u64()?,
            received_bytes: fields.u64()?,
            lost: fields.u64()?,
            reordered: fields.u64()?,
            duplicates: fields.u64()?,
            jitter: Duration::from_micros(fields.u64()?),
        };
        if report.received.checked_add(report.lost) != Some(sent) {
            return Err(Error::InvalidMessage("report does not match packets sent"));
        }
        Ok(report)
    }
}

fn micros(duration: Duration) -> u64 {
    u64::try_from(duration.as_micros()).unwrap_or(u64::MAX)
}

fn encode_numbers(numbers: &[u64]) -> Vec<u8> {
    numbers.iter().flat_map(|number| number.to_be_bytes()).collect()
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
