//! Commands besides the speed test: ping and path MTU.

mod common;

use std::net::UdpSocket;

use common::{RunningServer, assert_success, run_program, stderr, stdout};

fn run(command: &str, server: &RunningServer, options: &[&str]) -> std::process::Output {
    let (host, port) = (server.address.ip().to_string(), server.address.port().to_string());
    run_program(&[&[command, &host, "--port", &port], options].concat())
}

#[test]
fn ping_shows_every_round_trip_and_a_summary() {
    let mut server = RunningServer::start();
    let output = run("ping", &server, &["--count", "5", "--interval", "20"]);
    assert_success(&output);
    let text = stdout(&output);
    assert_eq!(text.lines().filter(|line| line.ends_with(" ms")).count(), 5, "{text}");
    assert!(text.contains("(5 samples)"), "{text}");
    server.assert_serves_a_test();
}

#[test]
fn ping_respects_the_limit_of_the_server() {
    let server = RunningServer::start_with_options(&["--max-duration", "2"]);
    let output = run("ping", &server, &["--count", "30", "--interval", "100"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("2 seconds"), "{}", stderr(&output));
}

/// macOS sends no datagram above 9216 bytes by default, which is less than its loopback takes.
#[cfg(target_os = "macos")]
#[test]
fn path_mtu_is_that_of_the_interface_and_not_the_default_datagram_limit() {
    for address in ["127.0.0.1", "::1"] {
        let server = RunningServer::start_on(address);
        let output = run("mtu", &server, &[]);
        assert_success(&output);
        assert!(stdout(&output).ends_with(": 16384 bytes\n"), "{}", stdout(&output));
    }
}

/// Loopback interfaces take packets of at least 16384 bytes on the supported systems.
#[test]
fn path_mtu_of_the_loopback_is_large() {
    let mut server = RunningServer::start();
    let output = run("mtu", &server, &[]);
    assert_success(&output);
    let text = stdout(&output);
    let bytes: u32 = text.trim().trim_end_matches(" bytes").rsplit(' ').next().unwrap().parse().unwrap();
    assert!((9216..=65_535).contains(&bytes), "{text}");
    server.assert_serves_a_test();
}

#[test]
fn path_mtu_names_an_occupied_udp_port() {
    let server = RunningServer::start();
    let _occupied = UdpSocket::bind(server.address).unwrap();
    let output = run("mtu", &server, &[]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("UDP port is unavailable"), "{}", stderr(&output));
}
