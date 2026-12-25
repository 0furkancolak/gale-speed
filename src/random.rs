use std::hash::{BuildHasher, Hasher, RandomState};

use crate::error::{Error, Result};
use crate::handshake::Nonce;

/// A value other hosts cannot guess, taken from the random keys the standard library
/// already gets from the operating system.
pub fn session_token() -> u64 {
    RandomState::new().build_hasher().finish()
}

/// Random bytes good enough for cryptography.
pub fn nonce() -> Result<Nonce> {
    let mut bytes = Nonce::default();
    getrandom::fill(&mut bytes).map_err(|_| Error::Randomness)?;
    Ok(bytes)
}

/// Filler that links with built-in compression cannot shrink.
pub fn incompressible_bytes(length: usize) -> Vec<u8> {
    let mut state = session_token() | 1;
    let mut bytes = Vec::with_capacity(length + size_of::<u64>());
    while bytes.len() < length {
        state = next_xorshift(state);
        bytes.extend_from_slice(&state.to_le_bytes());
    }
    bytes.truncate(length);
    bytes
}

fn next_xorshift(mut state: u64) -> u64 {
    state ^= state << 13;
    state ^= state >> 7;
    state ^= state << 17;
    state
}
