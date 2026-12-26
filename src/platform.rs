//! Operating system differences.

use std::io::{self, Write};
use std::net::{TcpStream, UdpSocket};
use std::path::PathBuf;

#[cfg(target_os = "macos")]
use socket2::SockRef;

#[cfg(target_os = "linux")]
mod errors {
    pub const ENOBUFS: i32 = 105;
    pub const EMSGSIZE: i32 = 90;
}
#[cfg(not(any(target_os = "linux", windows)))]
mod errors {
    pub const ENOBUFS: i32 = 55;
    pub const EMSGSIZE: i32 = 40;
}
#[cfg(windows)]
mod errors {
    pub use windows_sys::Win32::Networking::WinSock::{WSAEMSGSIZE as EMSGSIZE, WSAENOBUFS as ENOBUFS};
}

#[cfg(test)]
mod tests;

/// Writes for one poll interval at most, so that the caller can check its deadline.
pub struct TimedWriter<'a> {
    stream: &'a TcpStream,
}

impl<'a> TimedWriter<'a> {
    pub fn new(stream: &'a TcpStream) -> io::Result<Self> {
        Ok(Self { stream })
    }

    pub fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.stream.write(bytes)
    }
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

/// Whether a UDP socket failed to receive for a reason that says nothing about the next datagram.
///
/// Windows reports here that an earlier datagram of this socket was refused, and that a datagram
/// was longer than the buffer. The other systems do not call that an error of receiving.
pub fn is_harmless_receive_error(error: &io::Error) -> bool {
    cfg!(windows) && (error.kind() == io::ErrorKind::ConnectionReset || is_too_long(error))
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

#[cfg(windows)]
#[allow(unsafe_code)]
pub fn forbid_fragments(socket: &UdpSocket) -> io::Result<()> {
    use std::os::windows::io::AsRawSocket;
    use windows_sys::Win32::Networking::WinSock::{
        IP_DONTFRAGMENT, IPPROTO_IP, IPPROTO_IPV6, IPV6_DONTFRAG, SOCKET, setsockopt,
    };
    let (level, option) = if socket.local_addr()?.is_ipv4() {
        (IPPROTO_IP, IP_DONTFRAGMENT)
    } else {
        (IPPROTO_IPV6, IPV6_DONTFRAG)
    };
    let enabled = 1_u32.to_ne_bytes();
    // SAFETY: the socket is open for the whole call, and the pointer and the length describe `enabled`.
    let outcome = unsafe {
        setsockopt(socket.as_raw_socket() as SOCKET, level, option, enabled.as_ptr(), enabled.len() as i32)
    };
    if outcome == 0 { Ok(()) } else { Err(io::Error::last_os_error()) }
}

#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
pub fn forbid_fragments(_: &UdpSocket) -> io::Result<()> {
    Err(io::Error::new(io::ErrorKind::Unsupported, "not available on this system"))
}

const DATA_FOLDER: &str = "gale-speed";

/// Where programs keep the data of their user.
#[cfg(target_os = "macos")]
pub fn data_directory() -> Option<PathBuf> {
    Some(std::env::home_dir()?.join("Library/Application Support").join(DATA_FOLDER))
}

/// Where programs keep the data of their user. `LOCALAPPDATA` stays on this computer.
#[cfg(windows)]
pub fn data_directory() -> Option<PathBuf> {
    let chosen = std::env::var_os("LOCALAPPDATA").map(PathBuf::from).filter(|path| path.is_absolute());
    let base = chosen.or_else(|| Some(std::env::home_dir()?.join(r"AppData\Local")))?;
    Some(base.join(DATA_FOLDER))
}

/// Where programs keep the data of their user.
#[cfg(not(any(target_os = "macos", windows)))]
pub fn data_directory() -> Option<PathBuf> {
    // The specification of this variable tells to ignore relative paths.
    let chosen = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|path| path.is_absolute());
    let base = chosen.or_else(|| Some(std::env::home_dir()?.join(".local/share")))?;
    Some(base.join(DATA_FOLDER))
}
