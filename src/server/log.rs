use std::io::{self, Write};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread;
use std::time::SystemTime;

use crate::timestamp::utc;

#[cfg(test)]
mod tests;

const WAITING_LINES: usize = 256;

/// Writes log lines on a thread of its own. When whoever reads the log is stuck, lines are
/// dropped so that sessions never wait for it.
#[derive(Clone)]
pub struct Log {
    lines: SyncSender<String>,
}

impl Log {
    pub fn start(output: impl Write + Send + 'static) -> io::Result<Self> {
        let (sender, receiver) = sync_channel(WAITING_LINES);
        thread::Builder::new().spawn(move || write_lines(output, &receiver))?;
        Ok(Self { lines: sender })
    }

    pub fn write(&self, message: String) {
        let line = format!("{} {message}", utc(SystemTime::now()));
        crate::error::diagnose(&line);
        let _ = self.lines.try_send(line);
    }
}

fn write_lines(mut output: impl Write, lines: &Receiver<String>) {
    for line in lines {
        // A closed log must not end the server.
        let _ = writeln!(output, "{line}");
    }
}
