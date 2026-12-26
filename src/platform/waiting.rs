//! Reading and writing for a limited time.
//!
//! After a timeout Windows leaves a socket in an undefined state: a read may fail with "I/O
//! operation in progress", and a write may report a timeout although its bytes have left. So
//! sockets never wait there. `within_timeout` waits for them and only then repeats the call.

use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use socket2::SockRef;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Wait {
    ToRead,
    ToWrite,
}

/// A connection whose calls end after the timeout of its socket.
pub struct Timed<'a>(pub &'a TcpStream);

impl Timed<'_> {
    pub fn peek(&self, buffer: &mut [u8]) -> io::Result<usize> {
        within_timeout(self.0, Wait::ToRead, || self.0.peek(buffer))
    }
}

impl Read for Timed<'_> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        within_timeout(self.0, Wait::ToRead, || self.0.read(buffer))
    }
}

impl Write for Timed<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        within_timeout(self.0, Wait::ToWrite, || self.0.write(bytes))
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

/// Every socket that is used with `within_timeout` gets its timeouts here.
#[cfg(not(windows))]
pub fn set_read_timeout<'s>(socket: impl Into<SockRef<'s>>, timeout: Duration) -> io::Result<()> {
    socket.into().set_read_timeout(Some(timeout))
}

#[cfg(windows)]
pub fn set_read_timeout<'s>(socket: impl Into<SockRef<'s>>, timeout: Duration) -> io::Result<()> {
    let socket = socket.into();
    socket.set_nonblocking(true)?;
    // Only remembered here, because a socket that never waits has no use for it.
    socket.set_read_timeout(Some(timeout))
}

/// Makes one call on a socket. The system itself ends it after the timeout.
#[cfg(not(windows))]
pub fn within_timeout<'s, T>(
    _socket: impl Into<SockRef<'s>>,
    _wait: Wait,
    mut call: impl FnMut() -> io::Result<T>,
) -> io::Result<T> {
    call()
}

/// Makes one call on a socket, and a second one if the socket gets ready before the timeout.
#[cfg(windows)]
pub fn within_timeout<'s, T>(
    socket: impl Into<SockRef<'s>>,
    wait: Wait,
    mut call: impl FnMut() -> io::Result<T>,
) -> io::Result<T> {
    match call() {
        Err(error) if error.kind() == io::ErrorKind::WouldBlock => {
            if is_ready_in_time(&socket.into(), wait)? { call() } else { Err(error) }
        }
        outcome => outcome,
    }
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn is_ready_in_time(socket: &SockRef, wait: Wait) -> io::Result<bool> {
    use std::os::windows::io::AsRawSocket;
    use windows_sys::Win32::Networking::WinSock::{POLLRDNORM, POLLWRNORM, SOCKET, WSAPOLLFD, WSAPoll};
    const FOREVER: i32 = -1;
    let (events, timeout) = match wait {
        Wait::ToRead => (POLLRDNORM, socket.read_timeout()?),
        Wait::ToWrite => (POLLWRNORM, socket.write_timeout()?),
    };
    let milliseconds = timeout
        .map_or(FOREVER, |timeout| i32::try_from(timeout.as_micros().div_ceil(1000)).unwrap_or(i32::MAX));
    let mut question = WSAPOLLFD { fd: socket.as_raw_socket() as SOCKET, events, revents: 0 };
    // SAFETY: the pointer refers to exactly one question, and the socket is open for the whole call.
    match unsafe { WSAPoll(&mut question, 1, milliseconds) } {
        0 => Ok(false),
        // A broken connection counts as ready, the repeated call then tells what is wrong.
        1 => Ok(true),
        _ => Err(io::Error::last_os_error()),
    }
}
