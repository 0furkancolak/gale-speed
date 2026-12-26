//! The shared key that decides who may use a server.

use std::fs;
use std::path::Path;

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

#[cfg(test)]
mod tests;

pub const KEY_VARIABLE: &str = "GALE_SPEED_KEY";
pub const PROOF_LENGTH: usize = 32;

/// Long enough that guessing over the network is hopeless.
const SHORTEST_KEY: usize = 16;
const LARGEST_KEY_FILE: u64 = 4096;

/// Has no `Debug` on purpose, so the key cannot end up in a log.
#[derive(Clone)]
pub struct Key(Hmac<Sha256>);

impl Key {
    pub fn new(text: &str) -> Result<Self, String> {
        let text = text.trim();
        if text.len() < SHORTEST_KEY {
            return Err(format!("the key must have at least {SHORTEST_KEY} characters"));
        }
        Self::from_bytes(text.as_bytes())
    }

    fn from_bytes(bytes: &[u8]) -> Result<Self, String> {
        Hmac::new_from_slice(bytes).map(Self).map_err(|error| error.to_string())
    }

    /// Reads the key from the file or else from the environment. Neither is an error.
    pub fn load(file: Option<&Path>) -> Result<Option<Self>, String> {
        let variable = std::env::var_os(KEY_VARIABLE);
        match (file, variable) {
            (Some(_), Some(_)) => Err(format!("use either --key-file or {KEY_VARIABLE}, not both")),
            (Some(path), None) => Self::read(path).map(Some),
            (None, Some(value)) => {
                let text = value.into_string().map_err(|_| format!("{KEY_VARIABLE} is not valid UTF-8"))?;
                Self::new(&text).map(Some)
            }
            (None, None) => Ok(None),
        }
    }

    fn read(path: &Path) -> Result<Self, String> {
        let explain = |problem: &dyn std::fmt::Display| format!("key file {}: {problem}", path.display());
        let metadata = fs::metadata(path).map_err(|error| explain(&error))?;
        if metadata.len() > LARGEST_KEY_FILE {
            return Err(explain(&"larger than 4096 bytes"));
        }
        if is_open_to_others(&metadata) {
            return Err(explain(&"other users can access it, use chmod 600"));
        }
        let text = fs::read_to_string(path).map_err(|error| explain(&error))?;
        Self::new(&text).map_err(|error| explain(&error))
    }

    /// Proves knowledge of the key for exactly these parts.
    pub fn prove(&self, parts: &[&[u8]]) -> [u8; PROOF_LENGTH] {
        self.code_over(parts).finalize().into_bytes().into()
    }

    /// Compares in constant time.
    pub fn accepts(&self, proof: &[u8; PROOF_LENGTH], parts: &[&[u8]]) -> bool {
        self.code_over(parts).verify_slice(proof).is_ok()
    }

    fn code_over(&self, parts: &[&[u8]]) -> Hmac<Sha256> {
        let mut code = self.0.clone();
        parts.iter().for_each(|part| code.update(part));
        code
    }
}

#[cfg(unix)]
fn is_open_to_others(metadata: &fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    const GROUP_AND_OTHERS: u32 = 0o077;
    metadata.permissions().mode() & GROUP_AND_OTHERS != 0
}

/// shortcut: Windows keeps access lists instead of a mode and they are not read here, the README
/// says so. To be replaced once a safe crate reads them.
#[cfg(windows)]
fn is_open_to_others(_: &fs::Metadata) -> bool {
    false
}
