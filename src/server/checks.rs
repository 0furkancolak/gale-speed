//! What a server does for clients that want no speed test.

use std::net::TcpStream;
use std::time::Instant;

use super::admission::{Admitted, reject};
use crate::connection::Control;
use crate::error::Result;
use crate::mtu;
use crate::protocol::{Message, Rejection};
use crate::random::session_token;
use crate::udp::bind_server_socket;

pub fn serve_latency(stream: TcpStream, admitted: &Admitted) -> Result<String> {
    let deadline = Instant::now() + admitted.purpose.time_limit() + super::IDLE_PHASE_LIMIT;
    admitted.accept(&stream, session_token())?;
    let mut control = Control::new(stream)?;
    super::answer_pings(&mut control, Message::Done, deadline)?;
    Ok("latency measured".to_owned())
}

pub fn serve_path_mtu(stream: TcpStream, admitted: &Admitted) -> Result<String> {
    let token = session_token();
    let socket = bind_server_socket(&stream).map_err(|_| reject(&stream, Rejection::UdpUnavailable))?;
    admitted.accept(&stream, token)?;
    let mut control = Control::new(stream)?;
    mtu::answer(&socket, token, &mut control, Instant::now() + admitted.purpose.time_limit())?;
    Ok("path MTU measured".to_owned())
}
