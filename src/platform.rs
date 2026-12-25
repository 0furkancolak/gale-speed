//! Operating system differences.

use std::io;
use std::net::UdpSocket;
use std::path::PathBuf;

#[cfg(target_os = "macos")]
use socket2::SockRef;

#[cfg(target_os = "linux")]
mod errors {
    pub const ENOBUFS: i32 = 105;
    pub const EMSGSIZE: i32 = 90;
}
#[cfg(not(target_os = "linux"))]
mod errors {
    pub const ENOBUFS: i32 = 55;
    pub const EMSGSIZE: i32 = 40;
}

/// macOS fails a UDP send with `ENOBUFS` when the interface queue is full, where Linux
/// usually blocks. The standard library has no `ErrorKind` for it.
pub fn is_send_queue_full(error: &io::Error) -> bool {
    error.raw_os_error() == Some(errors::ENOBUFS)
}

/// The datagram does not fit the interface or a known limit of the path.
pub fn is_too_long(error: &io::Error) -> bool {
    error.raw_os_error() == Some(errors::EMSGSIZE)
}

/// Makes the network drop datagrams that are too large instead of splitting them.
///
/// "Probe" also makes Linux ignore what it believes to know about the path already.
#[cfg(target_os = "linux")]
pub fn forbid_fragments(socket: &UdpSocket) -> io::Result<()> {
    use rustix::net::sockopt::{
        Ipv4PathMtuDiscovery, Ipv6PathMtuDiscovery, set_ip_mtu_discover, set_ipv6_mtu_discover,
    };
    if socket.local_addr()?.is_ipv4() {
        set_ip_mtu_discover(socket, Ipv4PathMtuDiscovery::PROBE)?;
    } else {
        set_ipv6_mtu_discover(socket, Ipv6PathMtuDiscovery::PROBE)?;
    }
    Ok(())
}

/// macOS also refuses datagrams that do not fit the send buffer, which has 9216 bytes by default.
#[cfg(target_os = "macos")]
pub fn forbid_fragments(socket: &UdpSocket) -> io::Result<()> {
    use nix::sys::socket::{setsockopt, sockopt};
    const LARGEST_DATAGRAM: usize = 65_535;
    SockRef::from(socket).set_send_buffer_size(LARGEST_DATAGRAM)?;
    if socket.local_addr()?.is_ipv4() {
        setsockopt(socket, sockopt::IpDontFrag, &true)?;
    } else {
        setsockopt(socket, sockopt::Ipv6DontFrag, &true)?;
    }
    Ok(())
}

#[cfg(not(any(target_os = "linux", target_os = "macos")))]
pub fn forbid_fragments(_: &UdpSocket) -> io::Result<()> {
    Err(io::Error::new(io::ErrorKind::Unsupported, "not available on this system"))
}

const DATA_FOLDER: &str = "gale-speed";

/// Where programs keep the data of their user.
#[cfg(target_os = "macos")]
pub fn data_directory() -> Option<PathBuf> {
    Some(std::env::home_dir()?.join("Library/Application Support").join(DATA_FOLDER))
}

/// Where programs keep the data of their user.
#[cfg(not(target_os = "macos"))]
pub fn data_directory() -> Option<PathBuf> {
    // The specification of this variable tells to ignore relative paths.
    let chosen = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|path| path.is_absolute());
    let base = chosen.or_else(|| Some(std::env::home_dir()?.join(".local/share")))?;
    Some(base.join(DATA_FOLDER))
}
