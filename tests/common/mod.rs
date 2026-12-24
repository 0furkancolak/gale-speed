//! Starts the real program and speaks its protocol by hand.
#![allow(dead_code)] // Each test file uses a different part of this module.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use gale_speed::protocol::{self, RESPONSE_LENGTH, Response};
use gale_speed::settings::{Direction, TestSettings, Transport, UdpSettings};

const PROGRAM: &str = env!("CARGO_BIN_EXE_gale-speed");
const PATIENCE: Duration = Duration::from_secs(20);

/// A server process on a free loopback port that is stopped with the test.
pub struct RunningServer {
    process: Child,
    pub address: SocketAddr,
}

impl RunningServer {
    pub fn start() -> Self {
        Self::start_with_log(Stdio::null())
    }

    /// The log goes to a pipe that stays open and is never read.
    pub fn start_with_unread_log() -> Self {
        Self::start_with_log(Stdio::piped())
    }

    fn start_with_log(log: Stdio) -> Self {
        let mut process = Command::new(PROGRAM)
            .args(["server", "--port", "0"])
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

impl Drop for RunningServer {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

pub fn client_command(server: SocketAddr, options: &[&str]) -> Command {
    let mut command = Command::new(PROGRAM);
    command.args(["client", &server.ip().to_string(), "--port", &server.port().to_string()]);
    command.args(options).stdout(Stdio::piped()).stderr(Stdio::piped());
    command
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
    TestSettings { transport: Transport::Tcp, direction: Direction::Upload, duration_secs }
}

pub fn udp_upload(payload_bytes: u16, duration_secs: u16) -> TestSettings {
    let udp = UdpSettings { rate_bps: 1_000_000, payload_bytes };
    TestSettings { transport: Transport::Udp(udp), direction: Direction::Upload, duration_secs }
}

pub fn request(mut stream: &TcpStream, settings: &TestSettings) -> Response {
    stream.write_all(&protocol::encode_request(settings)).unwrap();
    read_response(stream)
}

pub fn read_response(stream: &TcpStream) -> Response {
    protocol::decode_response(&read_array::<RESPONSE_LENGTH>(stream)).unwrap()
}

pub fn accepted_token(response: Response) -> u64 {
    match response {
        Response::Accepted { token } => token,
        Response::Rejected(rejection) => panic!("rejected: {rejection}"),
    }
}

pub fn read_array<const LENGTH: usize>(mut stream: &TcpStream) -> [u8; LENGTH] {
    let mut message = [0; LENGTH];
    stream.read_exact(&mut message).unwrap();
    message
}
