//! Reaches a server and gets its permission to run a test.

use std::io;
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::time::{Duration, Instant};

use socket2::{Domain, Socket, Type};

use crate::cli::Target;
use crate::connection::{prepare, read_message, send_message};
use crate::error::{Error, Result};
use crate::handshake::{Nonce, Transcript};
use crate::key::Key;
use crate::protocol::{self, Access, RESPONSE_LENGTH, Response};
use crate::random::nonce;
use crate::settings::TestSettings;
use crate::tcp::set_buffers;

const CONNECT_LIMIT: Duration = Duration::from_secs(5);
/// Restarts with every message about the queue, so a silent server is noticed.
const HANDSHAKE_LIMIT: Duration = Duration::from_secs(10);
const ANSWER_STEP: &str = "waiting for the server's handshake";

/// The connection on which the server has allowed the test.
pub struct Admitted {
    pub stream: TcpStream,
    pub server: SocketAddr,
    pub token: u64,
}

pub fn request_test(
    target: &Target,
    key: Option<&Key>,
    settings: &TestSettings,
    on_queued: &mut dyn FnMut(u64) -> Result<()>,
) -> Result<Admitted> {
    let stream = connect(&target.host, target.port)?;
    let server = stream.peer_addr()?;
    send_message(&stream, &protocol::encode_test_opening())?;
    let server_nonce = read_welcome(&stream, key)?;
    let transcript =
        Transcript { server_nonce, client_nonce: nonce()?, request: protocol::encode_request(settings) };
    send_request(&stream, &transcript, key)?;
    let token = await_turn(&stream, on_queued)?;
    let proof = read_message(&stream, Instant::now() + HANDSHAKE_LIMIT, ANSWER_STEP)?;
    match key {
        Some(key) if !transcript.is_from_server_with(key, token, &proof) => Err(Error::UnprovenServer),
        _ => Ok(Admitted { stream, server, token }),
    }
}

/// A key that the user gave must not be silently useless, so an open server is an error.
fn read_welcome(stream: &TcpStream, key: Option<&Key>) -> Result<Nonce> {
    match read_response(stream)? {
        Response::Welcome(Access::Open) if key.is_some() => Err(Error::OpenServer),
        Response::Welcome(_) => read_message(stream, Instant::now() + HANDSHAKE_LIMIT, ANSWER_STEP),
        Response::Rejected(rejection) => Err(Error::Rejected(rejection)),
        _ => Err(Error::InvalidMessage("expected a greeting")),
    }
}

/// Without a key the proof is empty and a server that needs one says so.
fn send_request(stream: &TcpStream, transcript: &Transcript, key: Option<&Key>) -> Result<()> {
    let proof = key.map(|key| transcript.client_proof(key)).unwrap_or_default();
    send_message(stream, &[&transcript.request[..], &transcript.client_nonce, &proof].concat())
}

fn await_turn(stream: &TcpStream, on_queued: &mut dyn FnMut(u64) -> Result<()>) -> Result<u64> {
    let mut last_position = None;
    loop {
        match read_response(stream)? {
            Response::Accepted { token } => return Ok(token),
            Response::Rejected(rejection) => return Err(Error::Rejected(rejection)),
            Response::Queued { position } => {
                if last_position.replace(position) != Some(position) {
                    on_queued(position)?;
                }
            }
            Response::Welcome(_) => return Err(Error::InvalidMessage("greeted twice")),
        }
    }
}

fn read_response(stream: &TcpStream) -> Result<Response> {
    let message: [u8; RESPONSE_LENGTH] = read_message(stream, Instant::now() + HANDSHAKE_LIMIT, ANSWER_STEP)?;
    protocol::decode_response(&message)
}

fn connect(host: &str, port: u16) -> Result<TcpStream> {
    let addresses =
        (host, port).to_socket_addrs().map_err(|source| Error::Resolve { host: host.to_owned(), source })?;
    let mut last_failure = io::Error::new(io::ErrorKind::NotFound, "the host has no address");
    for address in addresses {
        match connect_address(&address, None) {
            Ok(stream) => return Ok(stream),
            Err(error) => last_failure = error,
        }
    }
    Err(Error::Connect { host: host.to_owned(), source: last_failure })
}

pub fn connect_address(address: &SocketAddr, buffer_bytes: Option<u32>) -> io::Result<TcpStream> {
    let socket = Socket::new(Domain::for_address(*address), Type::STREAM, None)?;
    if let Some(bytes) = buffer_bytes {
        set_buffers(&socket, bytes)?;
    }
    socket.connect_timeout(&(*address).into(), CONNECT_LIMIT)?;
    let stream = TcpStream::from(socket);
    prepare(&stream)?;
    Ok(stream)
}
