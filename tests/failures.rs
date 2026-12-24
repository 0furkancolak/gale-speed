//! Misbehaving peers, interrupted tests and wrong input.

mod common;

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{Shutdown, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::thread;
use std::time::{Duration, Instant};

use common::{
    RunningServer, accepted_token, client_command, read_response, request, run_client, stderr, tcp_upload,
    udp_upload, wait_for_exit,
};
use gale_speed::protocol::{self, Rejection, Response};

const LONG_TEST_SECS: u16 = 300;

/// Runs `behaviour` for a single client on a free port.
fn fake_server(behaviour: impl FnOnce(TcpStream) + Send + 'static) -> SocketAddr {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    thread::spawn(move || behaviour(listener.accept().unwrap().0));
    address
}

/// Forwards TCP to the server and swallows UDP, like a firewall that drops it. Replies are
/// held back so that the server's clock always runs ahead of the client's.
fn tcp_only_relay(server: SocketAddr) -> SocketAddr {
    const REPLY_DELAY: Duration = Duration::from_secs(1);
    fake_server(move |mut client| {
        let _udp_sink = UdpSocket::bind(client.local_addr().unwrap()).unwrap();
        let mut upstream = TcpStream::connect(server).unwrap();
        let (mut client_input, mut upstream_output) =
            (client.try_clone().unwrap(), upstream.try_clone().unwrap());
        thread::spawn(move || {
            let _ = std::io::copy(&mut client_input, &mut upstream_output);
            let _ = upstream_output.shutdown(Shutdown::Write);
        });
        upstream.peek(&mut [0]).unwrap();
        thread::sleep(REPLY_DELAY);
        let _ = std::io::copy(&mut upstream, &mut client);
        let _ = client.shutdown(Shutdown::Write);
    })
}

fn assert_client_fails(server: SocketAddr, options: &[&str], expected: &str) {
    let output = run_client(server, options);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains(expected), "{}", stderr(&output));
}

/// The connection is closed by the server, whether or not input was left unread.
fn wait_until_closed(mut stream: &TcpStream) {
    let mut rest = Vec::new();
    if let Err(error) = stream.read_to_end(&mut rest) {
        assert_eq!(error.kind(), std::io::ErrorKind::ConnectionReset);
    }
}

#[test]
fn server_refuses_garbage_and_goes_on() {
    let mut server = RunningServer::start();
    let mut stream = server.connect();
    stream.write_all(b"GET / HTTP/1.1\r\nHost: x\r\n\r\n").unwrap();
    assert_eq!(read_response(&stream), Response::Rejected(Rejection::InvalidRequest));
    server.assert_serves_a_test();
}

#[test]
fn server_refuses_a_test_beyond_the_duration_limit() {
    let server = RunningServer::start();
    let response = request(&server.connect(), &tcp_upload(u16::MAX));
    assert_eq!(response, Response::Rejected(Rejection::InvalidRequest));
}

#[test]
fn server_refuses_another_protocol_version() {
    const VERSION_OFFSET: usize = 4;
    let server = RunningServer::start();
    let mut stream = server.connect();
    let mut message = protocol::encode_request(&tcp_upload(1));
    message[VERSION_OFFSET] += 1;
    stream.write_all(&message).unwrap();
    assert_eq!(read_response(&stream), Response::Rejected(Rejection::UnsupportedVersion));
}

#[test]
fn silent_client_does_not_block_others_and_is_dropped() {
    let mut server = RunningServer::start();
    let silent = server.connect();
    server.assert_serves_a_test();
    wait_until_closed(&silent);
}

#[test]
fn dripping_client_cannot_extend_the_handshake() {
    let server = RunningServer::start();
    let start = Instant::now();
    let mut stream = server.connect();
    let message = protocol::encode_request(&tcp_upload(1));
    for byte in &message[..message.len() - 1] {
        if stream.write_all(&[*byte]).is_err() {
            break;
        }
        thread::sleep(Duration::from_millis(400));
    }
    wait_until_closed(&stream);
    assert!(start.elapsed() < Duration::from_secs(10));
}

#[test]
fn accepted_client_that_sends_nothing_loses_its_slot() {
    let mut server = RunningServer::start();
    let idle = server.connect();
    accepted_token(request(&idle, &tcp_upload(LONG_TEST_SECS)));
    wait_until_closed(&idle);
    server.assert_serves_a_test();
}

#[test]
fn client_that_leaves_during_a_tcp_test_frees_the_server() {
    let mut server = RunningServer::start();
    let mut stream = server.connect();
    accepted_token(request(&stream, &tcp_upload(LONG_TEST_SECS)));
    stream.write_all(&[0; 1000]).unwrap();
    stream.shutdown(Shutdown::Both).unwrap();
    server.assert_serves_a_test();
}

#[test]
fn client_that_leaves_before_its_first_datagram_frees_the_server() {
    let mut server = RunningServer::start();
    let stream = server.connect();
    accepted_token(request(&stream, &udp_upload(100, LONG_TEST_SECS)));
    drop(stream);
    server.assert_serves_a_test();
}

#[test]
fn killed_clients_free_the_server_in_every_mode() {
    let mut server = RunningServer::start();
    for direction in ["upload", "download"] {
        for transport in [&[][..], &["--udp"][..]] {
            let options = [&["--duration", "300", "--direction", direction][..], transport].concat();
            let mut client = client_command(server.address, &options).spawn().unwrap();
            thread::sleep(Duration::from_millis(500));
            assert!(client.try_wait().unwrap().is_none(), "the client ended too early");
            client.kill().unwrap();
            client.wait().unwrap();
            server.assert_serves_a_test();
        }
    }
}

#[test]
fn client_ends_when_the_server_dies_during_a_test() {
    for options in [
        &["--direction", "upload"][..],
        &["--direction", "download"],
        &["--udp", "--direction", "upload"],
        &["--udp", "--direction", "download"],
    ] {
        let server = RunningServer::start();
        let options = [options, &["--duration", "300"]].concat();
        let mut client = client_command(server.address, &options).spawn().unwrap();
        thread::sleep(Duration::from_millis(500));
        assert!(client.try_wait().unwrap().is_none(), "the client ended too early");
        drop(server);
        let output = wait_for_exit(client);
        assert_eq!(output.status.code(), Some(1));
        assert!(stderr(&output).contains("closed the connection"), "{}", stderr(&output));
    }
}

#[test]
fn client_names_a_foreign_service() {
    let address = fake_server(|mut stream| {
        stream.write_all(b"SSH-2.0-OpenSSH_9.9\r\n").unwrap();
        thread::sleep(Duration::from_secs(2));
    });
    assert_client_fails(address, &[], "not a gale-speed server");
}

#[test]
fn client_gives_up_on_a_silent_server() {
    let address = fake_server(|stream| {
        thread::sleep(Duration::from_secs(20));
        drop(stream);
    });
    assert_client_fails(address, &[], "timed out");
}

#[test]
fn unread_log_does_not_stop_the_server() {
    // Enough refusals to fill the 64 KiB a Linux pipe holds.
    const REFUSED_CONNECTIONS: usize = 2000;
    let mut server = RunningServer::start_with_unread_log();
    for _ in 0..REFUSED_CONNECTIONS {
        let mut stream = server.connect();
        stream.write_all(&[0; protocol::REQUEST_LENGTH]).unwrap();
        assert_eq!(read_response(&stream), Response::Rejected(Rejection::InvalidRequest));
    }
    server.assert_serves_a_test();
}

/// Here the system answers each datagram with "port unreachable".
#[test]
fn client_explains_rejected_udp() {
    let address = fake_server(|mut stream| {
        let response = protocol::encode_response(Response::Accepted { token: 1 });
        stream.write_all(&response).unwrap();
        thread::sleep(Duration::from_secs(20));
    });
    assert_client_fails(address, &["--udp"], "firewall");
}

#[test]
fn client_explains_unreachable_udp() {
    let address = fake_server(|mut stream| {
        let response = protocol::encode_response(Response::Accepted { token: 1 });
        // Holds the UDP port without ever confirming that a datagram arrived.
        let _socket = UdpSocket::bind(stream.local_addr().unwrap()).unwrap();
        stream.write_all(&response).unwrap();
        thread::sleep(Duration::from_secs(20));
    });
    assert_client_fails(address, &["--udp"], "firewall");
}

#[test]
fn both_sides_explain_udp_dropped_on_the_way() {
    let mut server = RunningServer::start_with_unread_log();
    let relay = tcp_only_relay(server.address);
    assert_client_fails(relay, &["--udp"], "is a firewall blocking the port?");
    let log = server.next_log_line();
    assert!(log.contains("timed out while waiting for the client's first datagram"), "{log}");
}

#[test]
fn client_does_not_blame_a_firewall_when_the_server_leaves() {
    let address = fake_server(|mut stream| {
        stream.read_exact(&mut [0; protocol::REQUEST_LENGTH]).unwrap();
        let response = protocol::encode_response(Response::Accepted { token: 1 });
        stream.write_all(&response).unwrap();
    });
    assert_client_fails(address, &["--udp"], "closed the connection");
}

#[test]
fn client_ends_quietly_when_its_reader_leaves() {
    let server = RunningServer::start();
    let mut client = client_command(server.address, &["--duration", "3"]).spawn().unwrap();
    let mut first_line = String::new();
    BufReader::new(client.stdout.take().unwrap()).read_line(&mut first_line).unwrap();
    assert!(first_line.contains("TCP upload"));
    let output = wait_for_exit(client);
    assert_eq!((output.status.code(), stderr(&output).as_str()), (Some(0), ""));
}

#[test]
fn client_reports_a_refused_connection() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    drop(listener);
    assert_client_fails(address, &[], "cannot connect");
}

#[test]
fn version_is_printed() {
    let program = env!("CARGO_BIN_EXE_gale-speed");
    let output = std::process::Command::new(program).arg("--version").output().unwrap();
    common::assert_success(&output);
    assert_eq!(common::stdout(&output), concat!("gale-speed ", env!("CARGO_PKG_VERSION"), "\n"));
}

#[test]
fn wrong_arguments_exit_with_the_usage_code() {
    let server = SocketAddr::from(([127, 0, 0, 1], 1));
    let output = run_client(server, &["--duration", "0"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("duration") && stderr(&output).contains("Usage:"));
}
