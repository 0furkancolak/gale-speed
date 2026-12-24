//! Reading and writing the TCP control connection without ever blocking for long.

use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::thread;
use std::time::{Duration, Instant};

use crate::error::{Error, Result};

/// Longest time a single blocking call may take, so every loop can check its deadline.
pub const POLL_INTERVAL: Duration = Duration::from_millis(100);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeerState {
    Quiet,
    MessageWaiting,
    Closed,
}

/// Timeouts are set once here because macOS refuses to change them after a reset.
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
            Ok(0) => return Err(Error::Disconnected),
            Ok(count) => filled += count,
            Err(error) if is_retryable(&error) => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(message)
}

/// Waits for the first byte without consuming it.
pub fn wait_for_data(stream: &TcpStream, deadline: Instant, step: &'static str) -> Result<()> {
    while Instant::now() < deadline {
        match stream.peek(&mut [0]) {
            Ok(0) => return Err(Error::Disconnected),
            Ok(_) => return Ok(()),
            Err(error) if is_retryable(&error) => {}
            Err(error) => return Err(error.into()),
        }
    }
    Err(Error::Timeout(step))
}

/// Looks at the connection without waiting.
pub fn peer_state(stream: &TcpStream) -> Result<PeerState> {
    stream.set_nonblocking(true)?;
    let peeked = stream.peek(&mut [0]);
    stream.set_nonblocking(false)?;
    match peeked {
        Ok(0) => Ok(PeerState::Closed),
        Ok(_) => Ok(PeerState::MessageWaiting),
        Err(error) if is_retryable(&error) => Ok(PeerState::Quiet),
        Err(error) => Err(error.into()),
    }
}

/// Discards input until the peer closes. Closing with unread input would send a reset,
/// which can destroy the last message before the peer reads it.
pub fn drain_until_closed(mut stream: &TcpStream, limit: Duration) {
    let deadline = Instant::now() + limit;
    let mut discarded = vec![0; 64 * 1024];
    while Instant::now() < deadline {
        match stream.read(&mut discarded) {
            Ok(0) => return,
            Ok(_) => {}
            Err(error) if is_retryable(&error) => {}
            Err(_) => return,
        }
    }
}

/// Sleeps until `wake_at`, but never longer than one poll interval.
pub fn sleep_towards(wake_at: Instant) {
    let remaining = wake_at.saturating_duration_since(Instant::now());
    thread::sleep(remaining.min(POLL_INTERVAL));
}
