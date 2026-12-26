//! Finds servers in the local network.
//!
//! Only the `discover` command broadcasts, and only a server that was told to answers. An
//! answer is as long as the question, so a server cannot be used to flood somebody else.

use std::collections::BTreeMap;
use std::io::{self, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::thread;
use std::time::{Duration, Instant};

use crate::cli::DiscoverOptions;
use crate::connection::{POLL_INTERVAL, is_retryable};
use crate::display::{print_line, print_lines};
use crate::error::{Error, Result};
use crate::platform::{Wait, is_harmless_receive_error, set_read_timeout, within_timeout};
use crate::protocol::{Access, VERSION};
use crate::random::nonce;
use message::{Announcement, MESSAGE_LENGTH, Question};

mod message;

const REPEAT_INTERVAL: Duration = Duration::from_millis(300);
/// Broadcasts are not repeated by the network when they get lost.
const QUESTIONS: u32 = 3;
/// Keeps a hostile network from filling the memory.
const MOST_SERVERS: usize = 256;

/// The address on which a server that listens on `bind` hears questions. Broadcasts only
/// reach sockets that listen on all addresses, so other choices cannot work.
pub fn listening_address(bind: IpAddr) -> Result<Ipv4Addr> {
    match bind {
        _ if bind.is_unspecified() => Ok(Ipv4Addr::UNSPECIFIED),
        IpAddr::V4(ip) if ip.is_loopback() => Ok(ip),
        _ => Err(Error::NotDiscoverable),
    }
}

/// Answers questions on a thread of its own for as long as the program runs.
pub fn start_answering(socket: UdpSocket, announcement: Announcement) -> io::Result<()> {
    thread::Builder::new().spawn(move || answer_forever(&socket, announcement)).map(|_| ())
}

pub fn announcement(test_port: u16, access: Access) -> Announcement {
    Announcement { version: VERSION, test_port, access }
}

fn answer_forever(socket: &UdpSocket, announcement: Announcement) {
    let mut buffer = [0; MESSAGE_LENGTH + 1];
    loop {
        match socket.recv_from(&mut buffer) {
            Ok((length, source)) => {
                if let Some(question) = Question::decode(&buffer[..length]) {
                    // Whoever asks repeats the question when an answer is lost.
                    let _ = socket.send_to(&announcement.encode(question), source);
                }
            }
            // Some systems report an unreachable asker here. A pause avoids a busy loop.
            Err(_) => thread::sleep(POLL_INTERVAL),
        }
    }
}

pub fn run(options: &DiscoverOptions, output: &mut dyn Write) -> Result<()> {
    let servers = find(SocketAddr::from((options.address, options.port)), options.timeout)?;
    if servers.is_empty() {
        return Err(Error::NothingFound);
    }
    print_line(output, "Found:")?;
    print_lines(output, &servers.iter().map(|(ip, server)| describe(*ip, server)).collect::<Vec<_>>())
}

fn describe(ip: IpAddr, server: &Announcement) -> String {
    let access = match server.access {
        Access::Open => "",
        Access::KeyRequired => ", needs a key",
    };
    let version = if server.version == VERSION { "" } else { ", another version of gale-speed" };
    format!("  {ip} port {}{access}{version}", server.test_port)
}

fn find(address: SocketAddr, timeout: Duration) -> Result<BTreeMap<IpAddr, Announcement>> {
    let question = Question::new(&nonce()?);
    let is_local = address.ip().is_loopback();
    let own_ip = if is_local { Ipv4Addr::LOCALHOST } else { Ipv4Addr::UNSPECIFIED };
    let socket = UdpSocket::bind((own_ip, 0))?;
    socket.set_broadcast(true)?;
    set_read_timeout(&socket, POLL_INTERVAL)?;

    let start = Instant::now();
    let mut asked = 0;
    let mut servers = BTreeMap::new();
    let mut buffer = [0; MESSAGE_LENGTH + 1];
    while start.elapsed() < timeout && servers.len() < MOST_SERVERS {
        if asked < QUESTIONS && start.elapsed() >= REPEAT_INTERVAL * asked {
            within_timeout(&socket, Wait::ToWrite, || socket.send_to(&question.encode(), address))?;
            asked += 1;
        }
        match within_timeout(&socket, Wait::ToRead, || socket.recv_from(&mut buffer)) {
            Ok((length, source)) => {
                if let Some(server) = Announcement::decode(&buffer[..length], question) {
                    servers.insert(source.ip(), server);
                }
            }
            Err(error)
                if is_retryable(&error)
                    || is_harmless_receive_error(&error)
                    || error.kind() == io::ErrorKind::ConnectionRefused => {}
            Err(error) => return Err(error.into()),
        }
    }
    Ok(servers)
}
