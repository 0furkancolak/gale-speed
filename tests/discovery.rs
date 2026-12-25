//! Finding servers, only on the loopback interface.

mod common;

use std::io::{BufRead, BufReader};
use std::net::{SocketAddr, UdpSocket};
use std::process::{Child, Command, Output, Stdio};
use std::time::Duration;

use common::{assert_success, run_program, stderr, stdout};

/// Tells its two addresses and is stopped with the test.
struct DiscoverableServer {
    process: Child,
    test: SocketAddr,
    discovery: SocketAddr,
}

impl DiscoverableServer {
    fn start() -> Self {
        let mut process = Command::new(env!("CARGO_BIN_EXE_gale-speed"))
            .args(["server", "--port", "0", "--discoverable", "--discovery-port", "0"])
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let mut lines = BufReader::new(process.stdout.take().unwrap()).lines();
        let mut next_address = |label: &str| {
            let line = lines.next().unwrap().unwrap();
            line.strip_prefix(label).unwrap().parse().unwrap()
        };
        let (test, discovery) = (next_address("Listening on "), next_address("Discoverable on "));
        Self { process, test, discovery }
    }
}

impl Drop for DiscoverableServer {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

fn discover(port: u16) -> Output {
    let port = port.to_string();
    run_program(&["discover", "--address", "127.0.0.1", "--discovery-port", &port, "--timeout", "1"])
}

#[test]
fn a_discoverable_server_tells_its_port() {
    let server = DiscoverableServer::start();
    assert!(server.discovery.ip().is_loopback());
    let output = discover(server.discovery.port());
    assert_success(&output);
    let expected = format!("127.0.0.1 port {}\n", server.test.port());
    assert!(stdout(&output).contains(&expected), "{}", stdout(&output));
}

#[test]
fn nothing_found_is_a_failure_that_says_what_to_do() {
    let silent = UdpSocket::bind("127.0.0.1:0").unwrap();
    let output = discover(silent.local_addr().unwrap().port());
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("--discoverable"), "{}", stderr(&output));
}

#[test]
fn a_server_does_not_answer_other_datagrams() {
    let server = DiscoverableServer::start();
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    socket.set_read_timeout(Some(Duration::from_millis(300))).unwrap();
    for datagram in [&b"hello"[..], &[0; 32], &[0; 2000]] {
        socket.send_to(datagram, server.discovery).unwrap();
        assert!(socket.recv(&mut [0; 100]).is_err());
    }
    assert_success(&discover(server.discovery.port()));
}

#[test]
fn an_address_that_broadcasts_cannot_reach_is_refused() {
    let output = run_program(&["server", "--bind", "::1", "--port", "0", "--discoverable"]);
    // Without IPv6 the address itself is the problem.
    let text = stderr(&output);
    assert!(text.contains("--bind 0.0.0.0") || text.contains("cannot listen"), "{text}");
}
