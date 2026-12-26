//! Misbehaving peers, interrupted tests and wrong input.

mod common;

use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::process::Child;
use std::thread;
use std::time::{Duration, Instant};

use common::{
    RawTest, RunningServer, accept_client, accepted_token, client_command, read_response, request,
    run_client, stderr, tcp_upload, udp_upload, wait_for_exit,
};
use gale_speed::error::Error;
use gale_speed::protocol::{self, AbortReason, Access, Join, Message, Rejection, Response};
use gale_speed::server::listen_on_free_port;
use gale_speed::settings::Direction;

const LONG_TEST_SECS: u16 = 300;
/// The idle latency measurement comes first.
const UNTIL_TRAFFIC_FLOWS: Duration = Duration::from_millis(1500);
/// The server allows five seconds of silence. This leaves room for a busy machine, which needed
/// more than twelve seconds once, and is far below the length of the tests that get stuck.
const STALL_NOTICED: Duration = Duration::from_secs(20);

/// Runs `behaviour` for a single client on a free port.
fn fake_server(behaviour: impl FnOnce(TcpStream) + Send + 'static) -> SocketAddr {
    let listener = listen_on_free_port(Ipv4Addr::LOCALHOST.into()).unwrap();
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
        // Windows also uses the second kind when its own side has unread input.
        assert!(matches!(error.kind(), ErrorKind::ConnectionReset | ErrorKind::ConnectionAborted), "{error}");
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
    let mut message = protocol::encode_test_opening();
    message[VERSION_OFFSET] += 1;
    stream.write_all(&message).unwrap();
    assert_eq!(read_response(&stream), Response::Rejected(Rejection::UnsupportedVersion));
}

/// What 0.1.0 and 0.2.0 sent for `client HOST --duration 1 --direction upload`.
#[test]
fn server_tells_old_clients_that_the_versions_differ() {
    const VERSION_1_REQUEST: &[u8; 19] = b"GALE\x01\x01\x01\x00\x01\0\0\0\0\0\0\0\0\0\0";
    const VERSION_2_REQUEST: &[u8; 19] = b"GALE\x02\x01\x01\x00\x01\0\x01\0\0\0\0\0\0\0\0";
    let server = RunningServer::start();
    for old_request in [VERSION_1_REQUEST, VERSION_2_REQUEST] {
        let mut stream = server.connect();
        stream.write_all(old_request).unwrap();
        assert_eq!(read_response(&stream), Response::Rejected(Rejection::UnsupportedVersion));
    }
}

/// What 0.1.0 and 0.2.0 servers answer to a request of any other version.
#[test]
fn client_tells_that_an_old_server_has_another_version() {
    const VERSION_1_REJECTION: &[u8; 14] = b"GALE\x01\x03\0\0\0\0\0\0\0\0";
    const VERSION_2_REJECTION: &[u8; 14] = b"GALE\x02\x03\0\0\0\0\0\0\0\0";
    for old_rejection in [VERSION_1_REJECTION, VERSION_2_REJECTION] {
        let address = fake_server(|mut stream| {
            stream.read_exact(&mut [0; protocol::OPENING_LENGTH]).unwrap();
            stream.write_all(old_rejection).unwrap();
        });
        assert_client_fails(address, &[], "versions differ");
    }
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
    let message = protocol::encode_test_opening();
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
    let mut test = RawTest::request(&server, &tcp_upload(LONG_TEST_SECS));
    let mut data = test.join_upload(&server);
    data.write_all(&[0; 1000]).unwrap();
    data.shutdown(Shutdown::Both).unwrap();
    drop(test);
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

fn assert_ended_as_stalled(test: &mut RawTest, started: Instant) {
    let outcome = test.next_outcome();
    assert!(matches!(outcome, Err(Error::Aborted(AbortReason::Stalled))), "{outcome:?}");
    assert!(started.elapsed() < STALL_NOTICED);
}

#[test]
fn stuck_tcp_client_loses_its_slot() {
    let mut server = RunningServer::start();
    let mut test = RawTest::request(&server, &tcp_upload(LONG_TEST_SECS));
    let mut data = test.join_upload(&server);
    data.write_all(&[0; 100_000]).unwrap();
    assert_ended_as_stalled(&mut test, Instant::now());
    drop(test);
    server.assert_serves_a_test();
}

#[test]
fn dripping_tcp_client_loses_its_slot_although_it_keeps_pinging() {
    let mut server = RunningServer::start();
    let mut test = RawTest::request(&server, &tcp_upload(LONG_TEST_SECS));
    let mut data = test.join_upload(&server);
    let started = Instant::now();
    let error = loop {
        assert!(started.elapsed() < STALL_NOTICED, "the server is still waiting");
        let _ = data.write(&[0]);
        let _ = test.control.send(&Message::Ping(1));
        match test.next_outcome() {
            Ok(message) => assert_eq!(message, Message::Pong(1)),
            Err(error) => break error,
        }
        thread::sleep(Duration::from_millis(200));
    };
    assert!(matches!(error, Error::Aborted(AbortReason::Stalled)), "{error:?}");
    drop(test);
    server.assert_serves_a_test();
}

#[test]
fn stuck_udp_client_loses_its_slot() {
    let mut server = RunningServer::start();
    let mut test = RawTest::request(&server, &udp_upload(100, LONG_TEST_SECS));
    let _socket = test.open_udp(&server);
    assert_ended_as_stalled(&mut test, Instant::now());
    drop(test);
    server.assert_serves_a_test();
}

#[cfg(unix)]
fn suspend_process(client: &Child) {
    let signal = std::process::Command::new("kill").args(["-STOP", &client.id().to_string()]).status();
    assert!(signal.unwrap().success());
}

#[cfg(windows)]
#[allow(unsafe_code)]
fn suspend_process(client: &Child) {
    use std::os::windows::io::{AsRawHandle, RawHandle};

    // The documented functions only suspend single threads.
    #[link(name = "ntdll")]
    unsafe extern "system" {
        fn NtSuspendProcess(process: RawHandle) -> i32;
    }
    // SAFETY: the handle stays open during the call, which takes no other argument.
    assert_eq!(unsafe { NtSuspendProcess(client.as_raw_handle()) }, 0);
}

/// A suspended process keeps its connections open but neither reads nor writes.
#[test]
fn suspended_clients_lose_their_slot_in_every_mode() {
    let suspend = |options: &'static [&'static str]| {
        let mut server = RunningServer::start_with_unread_log();
        let options = [options, &["--duration", "300"]].concat();
        let mut client = client_command(server.address, &options).spawn().unwrap();
        thread::sleep(UNTIL_TRAFFIC_FLOWS);
        suspend_process(&client);
        let suspended = Instant::now();
        let log = server.next_log_line();
        let noticed_after = suspended.elapsed();
        client.kill().unwrap();
        client.wait().unwrap();
        assert!(log.contains("no test data moved"), "{options:?}: {log}");
        assert!(noticed_after < STALL_NOTICED, "{options:?}: {noticed_after:?}");
        server.assert_serves_a_test();
    };
    thread::scope(|scope| {
        scope.spawn(|| suspend(&["--direction", "upload"]));
        scope.spawn(|| suspend(&["--direction", "download"]));
        scope.spawn(|| suspend(&["--udp", "--rate", "1M", "--direction", "upload"]));
        scope.spawn(|| suspend(&["--udp", "--rate", "1M", "--direction", "download"]));
    });
}

#[test]
fn data_stream_without_a_test_is_dropped() {
    let mut server = RunningServer::start();
    let mut stream = server.connect();
    let join = Join { token: 1, direction: Direction::Upload, index: 0 };
    stream.write_all(&protocol::encode_join(&join)).unwrap();
    wait_until_closed(&stream);
    server.assert_serves_a_test();
}

#[test]
fn missing_data_streams_end_the_test() {
    let server = RunningServer::start();
    let started = Instant::now();
    let mut test = RawTest::request(&server, &tcp_upload(LONG_TEST_SECS));
    assert_ended_as_stalled(&mut test, started);
}

#[test]
fn killed_clients_free_the_server_in_every_mode() {
    let mut server = RunningServer::start();
    for direction in ["upload", "download"] {
        for transport in [&[][..], &["--udp"][..]] {
            let options = [&["--duration", "300", "--direction", direction][..], transport].concat();
            let mut client = client_command(server.address, &options).spawn().unwrap();
            thread::sleep(UNTIL_TRAFFIC_FLOWS);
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
        thread::sleep(UNTIL_TRAFFIC_FLOWS);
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
        stream.write_all(&[0; protocol::OPENING_LENGTH]).unwrap();
        assert_eq!(read_response(&stream), Response::Rejected(Rejection::InvalidRequest));
    }
    server.assert_serves_a_test();
}

/// Here the system answers each datagram with "port unreachable".
#[test]
fn client_explains_rejected_udp() {
    let address = fake_server(|stream| {
        accept_client(&stream, Access::Open, 1);
        thread::sleep(Duration::from_secs(20));
    });
    assert_client_fails(address, &["--udp"], "firewall");
}

#[test]
fn client_explains_unreachable_udp() {
    let address = fake_server(|stream| {
        // Holds the UDP port without ever confirming that a datagram arrived.
        let _socket = UdpSocket::bind(stream.local_addr().unwrap()).unwrap();
        accept_client(&stream, Access::Open, 1);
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
    let address = fake_server(|stream| accept_client(&stream, Access::Open, 1));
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

#[test]
fn an_empty_host_is_a_usage_error() {
    let output = common::run_program(&["ping", ""]);
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("a host is required"), "{}", stderr(&output));
}

#[test]
fn help_for_a_reader_that_has_left_is_no_failure() {
    for argument in ["--help", "--version", "completions"] {
        let (reader, writer) = std::io::pipe().unwrap();
        drop(reader);
        let mut command = std::process::Command::new(env!("CARGO_BIN_EXE_gale-speed"));
        command.arg(argument).args((argument == "completions").then_some("bash"));
        let output = command.stdout(writer).output().unwrap();
        common::assert_success(&output);
    }
}
