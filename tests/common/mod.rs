//! Starts the real program and speaks its protocol by hand.
#![allow(dead_code)] // Each test file uses a different part of this module.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream, UdpSocket};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use gale_speed::connection::Control;
use gale_speed::key::{KEY_VARIABLE, PROOF_LENGTH};
use gale_speed::protocol::{
    self, Access, Join, Message, NONCE_LENGTH, OPENING_LENGTH, Purpose, REQUEST_LENGTH, RESPONSE_LENGTH,
    Response,
};
use gale_speed::settings::{Direction, TcpSettings, TestSettings, Traffic, Transport, UdpSettings};
use gale_speed::udp::datagram::hello;
use serde_json::Value;

const PROGRAM: &str = env!("CARGO_BIN_EXE_gale-speed");
const PATIENCE: Duration = Duration::from_secs(20);

/// A server process on a free loopback port that is stopped with the test.
pub struct RunningServer {
    process: Child,
    pub address: SocketAddr,
}

impl RunningServer {
    pub fn start() -> Self {
        Self::start_with("127.0.0.1", &[], Stdio::null())
    }

    /// The log goes to a pipe that stays open and is never read.
    pub fn start_with_unread_log() -> Self {
        Self::start_with("127.0.0.1", &[], Stdio::piped())
    }

    pub fn start_on(address: &str) -> Self {
        Self::start_with(address, &[], Stdio::null())
    }

    pub fn start_with_options(options: &[&str]) -> Self {
        Self::start_with("127.0.0.1", options, Stdio::null())
    }

    fn start_with(address: &str, options: &[&str], log: Stdio) -> Self {
        let mut process = Command::new(PROGRAM)
            .args(["server", "--bind", address, "--port", "0"])
            .args(options)
            .env_remove(KEY_VARIABLE)
            .stdout(Stdio::piped())
            .stderr(log)
            .spawn()
            .unwrap();
        let mut line = String::new();
        BufReader::new(process.stdout.take().unwrap()).read_line(&mut line).unwrap();
        let address = line.trim().strip_prefix("Listening on ").unwrap().parse().unwrap();
        Self { process, address }
    }

    /// Reads the next log line of a server started with `start_with_unread_log`.
    pub fn next_log_line(&mut self) -> String {
        let mut line = String::new();
        BufReader::new(self.process.stderr.as_mut().unwrap()).read_line(&mut line).unwrap();
        line
    }

    pub fn connect(&self) -> TcpStream {
        let stream = TcpStream::connect(self.address).unwrap();
        stream.set_read_timeout(Some(PATIENCE)).unwrap();
        stream
    }

    pub fn is_running(&mut self) -> bool {
        self.process.try_wait().unwrap().is_none()
    }

    /// Proves that the server is still useful, not merely alive.
    pub fn assert_serves_a_test(&mut self) {
        assert!(self.is_running());
        let output = run_client(self.address, &["--duration", "1", "--direction", "upload"]);
        assert_success(&output);
    }
}

/// A test started by hand up to the point where data may flow.
pub struct RawTest {
    pub control: Control,
    pub token: u64,
}

impl RawTest {
    pub fn request(server: &RunningServer, settings: &TestSettings) -> Self {
        let stream = server.connect();
        let token = accepted_token(request(&stream, settings));
        let control = Control::new(stream).unwrap();
        control.send(&Message::Prepare).unwrap();
        Self { control, token }
    }

    pub fn join_upload(&mut self, server: &RunningServer) -> TcpStream {
        let mut data = server.connect();
        let join = Join { token: self.token, direction: Direction::Upload, index: 0 };
        data.write_all(&protocol::encode_join(&join)).unwrap();
        assert_eq!(self.next_message(), Message::Start);
        data
    }

    pub fn open_udp(&mut self, server: &RunningServer) -> UdpSocket {
        let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
        socket.connect(server.address).unwrap();
        socket.send(&hello(self.token, 0)).unwrap();
        assert_eq!(self.next_message(), Message::Start);
        socket
    }

    pub fn next_message(&mut self) -> Message {
        self.next_outcome().unwrap()
    }

    /// The next message, or the error that ended the test.
    pub fn next_outcome(&mut self) -> gale_speed::error::Result<Message> {
        let deadline = Instant::now() + PATIENCE;
        while Instant::now() < deadline {
            if let Some(message) = self.control.poll()? {
                return Ok(message);
            }
        }
        panic!("the server sent nothing");
    }
}

impl Drop for RunningServer {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

pub fn client_command(server: SocketAddr, options: &[&str]) -> Command {
    let mut command = Command::new(PROGRAM);
    command.args(["client", &server.ip().to_string(), "--port", &server.port().to_string()]);
    command.env_remove(KEY_VARIABLE).args(options).stdout(Stdio::piped()).stderr(Stdio::piped());
    command
}

/// Runs any command to its end.
pub fn run_program(arguments: &[&str]) -> Output {
    let mut command = Command::new(PROGRAM);
    command.env_remove(KEY_VARIABLE).args(arguments).stdout(Stdio::piped()).stderr(Stdio::piped());
    wait_for_exit(command.spawn().unwrap())
}

/// Runs a client to its end and fails the test instead of hanging when it never ends.
pub fn run_client(server: SocketAddr, options: &[&str]) -> Output {
    wait_for_exit(client_command(server, options).spawn().unwrap())
}

pub fn wait_for_exit(mut process: Child) -> Output {
    let deadline = Instant::now() + PATIENCE;
    while process.try_wait().unwrap().is_none() {
        if Instant::now() >= deadline {
            process.kill().unwrap();
            panic!("the program did not finish: {:?}", process.wait_with_output());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    process.wait_with_output().unwrap()
}

pub fn assert_success(output: &Output) {
    assert!(output.status.success(), "{}", stderr(output));
}

pub fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

pub fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

pub fn tcp_upload(duration_secs: u16) -> TestSettings {
    TestSettings {
        transport: Transport::Tcp(TcpSettings::default()),
        traffic: Traffic::OneWay(Direction::Upload),
        duration_secs,
        omit_secs: 0,
        parallel: 1,
    }
}

pub fn udp_upload(payload_bytes: u16, duration_secs: u16) -> TestSettings {
    let udp = UdpSettings { rate_bps: 1_000_000, payload_bytes };
    TestSettings { transport: Transport::Udp(udp), ..tcp_upload(duration_secs) }
}

/// Goes through the whole handshake with a server that needs no key.
pub fn request(stream: &TcpStream, settings: &TestSettings) -> Response {
    request_with_proof(stream, settings, [0; PROOF_LENGTH])
}

pub fn request_with_proof(
    mut stream: &TcpStream,
    settings: &TestSettings,
    proof: [u8; PROOF_LENGTH],
) -> Response {
    stream.write_all(&protocol::encode_test_opening()).unwrap();
    assert!(matches!(read_response(stream), Response::Welcome(_)));
    read_array::<NONCE_LENGTH>(stream);
    let request = protocol::encode_request(&Purpose::Test(*settings));
    stream.write_all(&[&request[..], &[0; NONCE_LENGTH], &proof].concat()).unwrap();
    let response = read_response(stream);
    if let Response::Accepted { .. } = response {
        read_array::<PROOF_LENGTH>(stream);
    }
    response
}

/// Plays a server without a key that accepts whatever the client asks for.
pub fn accept_client(mut stream: &TcpStream, access: Access, token: u64) {
    read_array::<OPENING_LENGTH>(stream);
    let mut greeting = protocol::encode_response(Response::Welcome(access));
    greeting.extend([0; NONCE_LENGTH]);
    stream.write_all(&greeting).unwrap();
    read_array::<{ REQUEST_LENGTH + NONCE_LENGTH + PROOF_LENGTH }>(stream);
    let mut acceptance = protocol::encode_response(Response::Accepted { token });
    acceptance.extend([0; PROOF_LENGTH]);
    stream.write_all(&acceptance).unwrap();
}

pub fn read_response(stream: &TcpStream) -> Response {
    protocol::decode_response(&read_array::<RESPONSE_LENGTH>(stream)).unwrap()
}

pub fn accepted_token(response: Response) -> u64 {
    match response {
        Response::Accepted { token } => token,
        other => panic!("not accepted: {other:?}"),
    }
}

pub fn read_array<const LENGTH: usize>(mut stream: &TcpStream) -> [u8; LENGTH] {
    let mut message = [0; LENGTH];
    stream.read_exact(&mut message).unwrap();
    message
}

pub fn run_json(server: &RunningServer, options: &[&str]) -> Value {
    let output = run_client(server.address, &[options, &["--json"]].concat());
    assert_success(&output);
    serde_json::from_slice(&output.stdout).unwrap()
}

pub fn number(value: &Value) -> f64 {
    value.as_f64().unwrap_or_else(|| panic!("not a number: {value}"))
}
