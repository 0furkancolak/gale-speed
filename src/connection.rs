//! Reading and writing TCP connections without ever blocking for long.

use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::thread;
use std::time::{Duration, Instant};

use crate::error::{Error, Result};
use crate::protocol::{AbortReason, MESSAGE_LENGTH, Message};

/// Longest time a single blocking call may take, so every loop can check its deadline.
pub const POLL_INTERVAL: Duration = Duration::from_millis(100);

/// Shorter than `POLL_INTERVAL`, because the control loop also prints and pings on time.
const CONTROL_POLL_INTERVAL: Duration = Duration::from_millis(20);
const DRAIN_LIMIT: Duration = Duration::from_secs(2);

/// Timeouts are set early and once because macOS refuses to change them after a reset.
pub fn prepare(stream: &TcpStream) -> io::Result<()> {
    stream.set_read_timeout(Some(POLL_INTERVAL))?;
    stream.set_write_timeout(Some(POLL_INTERVAL))?;
    stream.set_nodelay(true)
}

/// Whether the call only ran out of its poll interval and may be repeated.
pub fn is_retryable(error: &io::Error) -> bool {
    matches!(error.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut | io::ErrorKind::Interrupted)
}

pub fn send_message(mut stream: &TcpStream, message: &[u8]) -> Result<()> {
    Ok(stream.write_all(message)?)
}

/// Reads exactly `LENGTH` bytes. The deadline covers the whole message, so a peer that
/// drips single bytes cannot extend it.
pub fn read_message<const LENGTH: usize>(
    mut stream: &TcpStream,
    deadline: Instant,
    step: &'static str,
) -> Result<[u8; LENGTH]> {
    let mut message = [0; LENGTH];
    let mut filled = 0;
    while filled < LENGTH {
        if Instant::now() >= deadline {
            return Err(Error::Timeout(step));
        }
        match stream.read(&mut message[filled..]) {
            Ok(0) => {
                crate::error::diagnose(&format!(
                    "end of stream {}",
                    std::backtrace::Backtrace::force_capture()
                ));
                return Err(Error::Disconnected);
            }
            Ok(count) => filled += count,
            Err(error) if is_retryable(&error) => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(message)
}

/// Waits one poll interval and fails when the peer, which has nothing to say now, left or
/// spoke anyway.
pub fn expect_waiting_peer(stream: &TcpStream) -> Result<()> {
    match stream.peek(&mut [0]) {
        Ok(0) => Err(Error::Disconnected),
        Ok(_) => Err(Error::InvalidMessage("not expected before the test starts")),
        Err(error) if is_retryable(&error) => Ok(()),
        Err(error) => Err(error.into()),
    }
}

/// Sleeps until `wake_at`, but never longer than one poll interval.
pub fn sleep_towards(wake_at: Instant) {
    let remaining = wake_at.saturating_duration_since(Instant::now());
    thread::sleep(remaining.min(POLL_INTERVAL));
}

/// The connection that carries messages for the whole length of a test.
pub struct Control {
    stream: TcpStream,
    buffer: [u8; MESSAGE_LENGTH],
    filled: usize,
}

impl Control {
    pub fn new(stream: TcpStream) -> io::Result<Self> {
        stream.set_read_timeout(Some(CONTROL_POLL_INTERVAL))?;
        Ok(Self { stream, buffer: [0; MESSAGE_LENGTH], filled: 0 })
    }

    pub fn stream(&self) -> &TcpStream {
        &self.stream
    }

    pub fn send(&self, message: &Message) -> Result<()> {
        send_message(&self.stream, &message.encode())
    }

    /// Returns the next message, or `None` when none is complete after a short wait. An
    /// abort from the peer comes back as an error, whatever the caller was waiting for.
    pub fn poll(&mut self) -> Result<Option<Message>> {
        match self.stream.read(&mut self.buffer[self.filled..]) {
            Ok(0) => {
                crate::error::diagnose(&format!(
                    "end of stream {}",
                    std::backtrace::Backtrace::force_capture()
                ));
                return Err(Error::Disconnected);
            }
            Ok(count) => self.filled += count,
            Err(error) if is_retryable(&error) => {}
            Err(error) => return Err(error.into()),
        }
        if self.filled < MESSAGE_LENGTH {
            return Ok(None);
        }
        self.filled = 0;
        match Message::decode(&self.buffer)? {
            Message::Abort(reason) => Err(Error::Aborted(reason)),
            message => Ok(Some(message)),
        }
    }

    /// Notices a peer that leaves or speaks out of turn while this side waits for something
    /// that arrives elsewhere.
    pub fn expect_silence(&mut self) -> Result<()> {
        match self.poll()? {
            None => Ok(()),
            Some(_) => Err(Error::InvalidMessage("not expected before the test starts")),
        }
    }

    /// Tells the peer why the test ends here.
    pub fn abort(&mut self, reason: AbortReason) {
        // The peer may already be gone, which ends the test just as well.
        let _ = self.send(&Message::Abort(reason));
        self.drain();
    }

    /// Discards input until the peer closes. Closing with unread input would send a reset,
    /// which can destroy the last message before the peer reads it.
    pub fn drain(&mut self) {
        let deadline = Instant::now() + DRAIN_LIMIT;
        while Instant::now() < deadline {
            match self.stream.read(&mut self.buffer) {
                Ok(0) => return,
                Ok(_) => {}
                Err(error) if is_retryable(&error) => {}
                Err(_) => return,
            }
        }
    }
}
