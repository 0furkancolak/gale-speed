//! Decides which clients get to run a test, and when.

use std::net::TcpStream;
use std::sync::Arc;
use std::time::{Duration, Instant};

use super::queue::{TestQueue, Ticket, Turn};
use crate::connection::{expect_waiting_peer, read_message, send_message};
use crate::error::{Error, Result};
use crate::handshake::{Nonce, Transcript};
use crate::key::Key;
use crate::protocol::{self, Access, Purpose, REQUEST_LENGTH, Rejection, Response};
use crate::random::nonce;

pub const HANDSHAKE_LIMIT: Duration = Duration::from_secs(5);
/// Together with the streams of a running test this stays below the connection limit.
const QUEUE_CAPACITY: usize = 16;
const QUEUE_NOTICE_INTERVAL: Duration = Duration::from_secs(1);
/// The previous client needs a moment to leave, which is not worth a notice.
const FIRST_NOTICE_DELAY: Duration = Duration::from_millis(300);

pub struct Admission {
    pub key: Option<Key>,
    pub queue: Arc<TestQueue>,
    pub max_wait: Duration,
    pub max_duration: Duration,
}

/// A client whose turn has come but that has not been told yet.
pub struct Admitted<'a> {
    pub purpose: Purpose,
    transcript: Transcript,
    key: Option<&'a Key>,
}

impl Admission {
    pub fn admit(&self, stream: &TcpStream) -> Result<(Turn, Admitted<'_>)> {
        let transcript = self.exchange_nonces(stream)?;
        let purpose = protocol::decode_request(&transcript.request)
            .ok()
            .filter(Purpose::is_valid)
            .ok_or_else(|| reject(stream, Rejection::InvalidRequest))?;
        if purpose.time_limit() > self.max_duration && purpose != Purpose::PathMtu {
            return Err(reject(stream, Rejection::TooLong(self.max_duration.as_secs())));
        }
        let turn = self.wait_for_turn(stream)?;
        Ok((turn, Admitted { purpose, transcript, key: self.key.as_ref() }))
    }

    fn exchange_nonces(&self, stream: &TcpStream) -> Result<Transcript> {
        let access = if self.key.is_some() { Access::KeyRequired } else { Access::Open };
        let server_nonce = nonce()?;
        let mut greeting = protocol::encode_response(Response::Welcome(access));
        greeting.extend(server_nonce);
        send_message(stream, &greeting)?;

        let deadline = Instant::now() + HANDSHAKE_LIMIT;
        let step = "waiting for the client's request";
        let request: [u8; REQUEST_LENGTH] = read_message(stream, deadline, step)?;
        let client_nonce: Nonce = read_message(stream, deadline, step)?;
        let proof = read_message(stream, deadline, step)?;
        let transcript = Transcript { server_nonce, client_nonce, request };
        match &self.key {
            Some(key) if !transcript.is_from_client_with(key, &proof) => {
                Err(reject(stream, Rejection::WrongKey))
            }
            _ => Ok(transcript),
        }
    }

    fn wait_for_turn(&self, stream: &TcpStream) -> Result<Turn> {
        let ticket: Ticket =
            TestQueue::join(&self.queue, QUEUE_CAPACITY).ok_or_else(|| reject(stream, Rejection::Busy))?;
        let deadline = Instant::now() + self.max_wait;
        let mut next_notice = Instant::now() + FIRST_NOTICE_DELAY;
        loop {
            if let Some(turn) = ticket.take_turn() {
                return Ok(turn);
            }
            let now = Instant::now();
            if now >= deadline {
                return Err(reject(stream, Rejection::Busy));
            }
            if now >= next_notice {
                let position = ticket.position();
                send_message(stream, &protocol::encode_response(Response::Queued { position }))?;
                next_notice = now + QUEUE_NOTICE_INTERVAL;
            }
            expect_waiting_peer(stream)?;
        }
    }
}

impl Admitted<'_> {
    pub fn accept(&self, stream: &TcpStream, token: u64) -> Result<()> {
        let proof = self.key.map(|key| self.transcript.server_proof(key, token)).unwrap_or_default();
        let mut message = protocol::encode_response(Response::Accepted { token });
        message.extend(proof);
        send_message(stream, &message)
    }
}

/// Tells the client why, and returns the error to log. A client that has already gone does
/// not change the reason.
pub fn reject(stream: &TcpStream, rejection: Rejection) -> Error {
    let response = protocol::encode_response(Response::Rejected(rejection));
    let _ = send_message(stream, &response);
    Error::Rejected(rejection)
}
