//! Options that say which server to use.

use std::path::PathBuf;

use super::DEFAULT_PORT;
use super::values::{Arguments, parse_value, required};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub host: String,
    pub port: u16,
    pub key_file: Option<PathBuf>,
}

pub struct TargetFlags {
    host: Option<String>,
    port: u16,
    key_file: Option<PathBuf>,
}

impl TargetFlags {
    pub fn new() -> Self {
        Self { host: None, port: DEFAULT_PORT, key_file: None }
    }

    /// Takes the host and the options of this group. Everything else is an error, so this
    /// group is asked last.
    pub fn accept(&mut self, argument: String, rest: &mut Arguments) -> Result<(), String> {
        match argument.as_str() {
            "--port" => self.port = parse_value(&argument, rest.next())?,
            "--key-file" => self.key_file = Some(required(&argument, rest.next())?.into()),
            _ if argument.starts_with('-') => return Err(format!("unknown option {argument:?}")),
            _ if self.host.is_some() => return Err(format!("unexpected argument {argument:?}")),
            _ => self.host = Some(argument),
        }
        Ok(())
    }

    pub fn finish(self) -> Result<Target, String> {
        if self.port == 0 {
            return Err("--port must not be 0 for a client".to_owned());
        }
        let host = self.host.filter(|host| !host.is_empty()).ok_or("a host is required")?;
        Ok(Target { host, port: self.port, key_file: self.key_file })
    }
}
