use crate::handshake::Nonce;
use crate::protocol::{Access, Fields, VERSION};

#[cfg(test)]
mod tests;

/// Questions and answers have the same length.
pub const MESSAGE_LENGTH: usize = 32;
const MAGIC: [u8; 4] = *b"GALD";
const NUMBER_LENGTH: usize = 16;

mod kind {
    pub const QUESTION: u8 = 1;
    pub const ANSWER: u8 = 2;
}

mod access {
    pub const OPEN: u8 = 0;
    pub const KEY_REQUIRED: u8 = 1;
}

/// Holds a random number that answers repeat, so that nobody can answer unasked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Question([u8; NUMBER_LENGTH]);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Announcement {
    pub version: u8,
    pub test_port: u16,
    pub access: Access,
}

impl Question {
    pub fn new(nonce: &Nonce) -> Self {
        let mut number = [0; NUMBER_LENGTH];
        number.copy_from_slice(&nonce[..NUMBER_LENGTH]);
        Self(number)
    }

    pub fn encode(self) -> [u8; MESSAGE_LENGTH] {
        assemble(kind::QUESTION, VERSION, self, &[])
    }

    /// Accepts questions of every version, because the answer tells the own one.
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let (kind, _, question, _) = take_apart(bytes)?;
        (kind == kind::QUESTION).then_some(question)
    }
}

impl Announcement {
    pub fn encode(&self, question: Question) -> [u8; MESSAGE_LENGTH] {
        let [high, low] = self.test_port.to_be_bytes();
        let access = match self.access {
            Access::Open => access::OPEN,
            Access::KeyRequired => access::KEY_REQUIRED,
        };
        assemble(kind::ANSWER, self.version, question, &[high, low, access])
    }

    /// Returns `None` for anything but an answer to this question.
    pub fn decode(bytes: &[u8], question: Question) -> Option<Self> {
        let (kind, version, repeated, mut fields) = take_apart(bytes)?;
        if kind != kind::ANSWER || repeated != question {
            return None;
        }
        let test_port = fields.u16().ok()?;
        let access = match fields.u8().ok()? {
            access::OPEN => Access::Open,
            access::KEY_REQUIRED => Access::KeyRequired,
            _ => return None,
        };
        Some(Self { version, test_port, access })
    }
}

fn assemble(kind: u8, version: u8, question: Question, rest: &[u8]) -> [u8; MESSAGE_LENGTH] {
    let content = [&MAGIC[..], &[version, kind], &question.0, rest].concat();
    let mut bytes = [0; MESSAGE_LENGTH];
    for (target, byte) in bytes.iter_mut().zip(content) {
        *target = byte;
    }
    bytes
}

fn take_apart(bytes: &[u8]) -> Option<(u8, u8, Question, Fields<'_>)> {
    let mut fields = Fields(bytes);
    if bytes.len() != MESSAGE_LENGTH || fields.array() != Ok(MAGIC) {
        return None;
    }
    let version = fields.u8().ok()?;
    let kind = fields.u8().ok()?;
    let question = Question(fields.array().ok()?);
    Some((kind, version, question, fields))
}
