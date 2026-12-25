//! Proof that both sides of a handshake know the shared key.
//!
//! Each side contributes a random nonce, so an old handshake cannot be replayed. The labels
//! keep the proof of one side from being sent back as the proof of the other.

use crate::key::{Key, PROOF_LENGTH};
use crate::protocol::{NONCE_LENGTH, REQUEST_LENGTH};

#[cfg(test)]
mod tests;

const CLIENT_LABEL: &[u8] = b"gale-speed 3 client";
const SERVER_LABEL: &[u8] = b"gale-speed 3 server";

pub type Nonce = [u8; NONCE_LENGTH];
pub type Proof = [u8; PROOF_LENGTH];

/// Everything both sides have said. All parts have a fixed length, so their borders are clear.
pub struct Transcript {
    pub server_nonce: Nonce,
    pub client_nonce: Nonce,
    pub request: [u8; REQUEST_LENGTH],
}

impl Transcript {
    pub fn client_proof(&self, key: &Key) -> Proof {
        key.prove(&self.client_parts())
    }

    pub fn is_from_client_with(&self, key: &Key, proof: &Proof) -> bool {
        key.accepts(proof, &self.client_parts())
    }

    pub fn server_proof(&self, key: &Key, token: u64) -> Proof {
        key.prove(&self.server_parts(&token.to_be_bytes()))
    }

    pub fn is_from_server_with(&self, key: &Key, token: u64, proof: &Proof) -> bool {
        key.accepts(proof, &self.server_parts(&token.to_be_bytes()))
    }

    fn client_parts(&self) -> [&[u8]; 4] {
        [CLIENT_LABEL, &self.server_nonce, &self.client_nonce, &self.request]
    }

    fn server_parts<'a>(&'a self, token: &'a [u8]) -> [&'a [u8]; 5] {
        [SERVER_LABEL, &self.server_nonce, &self.client_nonce, &self.request, token]
    }
}
