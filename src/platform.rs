//! Operating system differences.

use std::io;

#[cfg(target_os = "linux")]
const ENOBUFS: i32 = 105;
#[cfg(not(target_os = "linux"))]
const ENOBUFS: i32 = 55;

/// macOS fails a UDP send with `ENOBUFS` when the interface queue is full, where Linux
/// usually blocks. The standard library has no `ErrorKind` for it.
pub fn is_send_queue_full(error: &io::Error) -> bool {
    error.raw_os_error() == Some(ENOBUFS)
}
