//! Complete tests between two real processes, and the numbers they report.

mod common;

use std::io::Write;
use std::net::UdpSocket;
use std::thread;
use std::time::Duration;

use common::{
    RunningServer, accepted_token, assert_success, read_array, request, run_client, stdout, udp_upload,
};
use gale_speed::protocol::{UDP_READY, UdpReport};
use gale_speed::udp::datagram::{DatagramWriter, hello};

fn interval_lines(text: &str) -> usize {
    text.lines().filter(|line| line.contains(" - ") && line.ends_with("bit/s")).count()
}

#[test]
fn tcp_reports_intervals_and_a_summary_for_both_directions() {
    let server = RunningServer::start();
    let output = run_client(server.address, &["--duration", "2"]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("TCP upload") && text.contains("TCP download"), "{text}");
    assert_eq!(text.matches("Summary:").count(), 2, "{text}");
    assert_eq!(interval_lines(&text), 4, "{text}");
    assert!(!text.contains(" 0.00 bit/s"), "{text}");
}

#[test]
fn udp_reports_loss_reordering_and_jitter_for_both_directions() {
    let server = RunningServer::start();
    let output = run_client(server.address, &["--udp", "--rate", "1M", "--duration", "2"]);
    assert_success(&output);
    let text = stdout(&output);
    assert!(text.contains("UDP upload") && text.contains("UDP download"), "{text}");
    for label in ["Lost ", "Reordered ", "jitter "] {
        assert_eq!(text.matches(label).count(), 2, "{text}");
    }
    assert_eq!(interval_lines(&text), 4, "{text}");
}

#[test]
fn udp_sender_keeps_the_target_rate() {
    let server = RunningServer::start();
    let options = ["--udp", "--rate", "1M", "--payload", "1000", "--duration", "2", "--direction", "upload"];
    let output = run_client(server.address, &options);
    assert_success(&output);
    let text = stdout(&output);
    let sent: u64 = text
        .split_once(" packets (")
        .and_then(|(before, _)| before.rsplit(' ').next())
        .unwrap()
        .parse()
        .unwrap();
    assert!((225..=250).contains(&sent), "{text}");
}

/// Sends a hand-made packet pattern, so the exact report is known in advance.
#[test]
fn server_counts_losses_reordering_and_duplicates_exactly() {
    const PAYLOAD_BYTES: u16 = 100;
    let server = RunningServer::start();
    let mut control = server.connect();
    let token = accepted_token(request(&control, &udp_upload(PAYLOAD_BYTES, 1)));

    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    socket.connect(server.address).unwrap();
    socket.send(&hello(token)).unwrap();
    assert_eq!(read_array(&control), UDP_READY);

    let mut writer = DatagramWriter::new(token, PAYLOAD_BYTES);
    for sequence in [0, 1, 3, 2, 2, 5] {
        socket.send(writer.data(sequence, Duration::ZERO)).unwrap();
    }
    let mut foreign_writer = DatagramWriter::new(token.wrapping_add(1), PAYLOAD_BYTES);
    socket.send(foreign_writer.data(4, Duration::ZERO)).unwrap();
    socket.send(b"garbage").unwrap();

    let sent: u64 = 7;
    control.write_all(&sent.to_be_bytes()).unwrap();
    let report = UdpReport::decode(&read_array(&control), sent).unwrap();
    assert_eq!((report.received, report.lost), (5, 2));
    assert_eq!((report.reordered, report.duplicates), (1, 1));
    assert_eq!(report.received_bytes, 5 * u64::from(PAYLOAD_BYTES));
}

#[test]
fn second_client_waits_or_is_told_that_the_server_is_busy() {
    let server = RunningServer::start();
    let address = server.address;
    let long_test = thread::spawn(move || run_client(address, &["--duration", "6", "--direction", "upload"]));
    thread::sleep(Duration::from_secs(1));
    let refused = run_client(address, &["--duration", "1"]);
    assert!(!refused.status.success());
    assert!(common::stderr(&refused).contains("busy"), "{}", common::stderr(&refused));
    assert_success(&long_test.join().unwrap());
}

#[test]
fn low_udp_rate_is_not_exceeded_in_a_short_test() {
    let server = RunningServer::start();
    let output = run_client(server.address, &["--udp", "--rate", "10K", "--duration", "1"]);
    assert_success(&output);
    let text = stdout(&output);
    assert_eq!(text.matches("Summary: 9.60 kbit/s sent, 9.60 kbit/s received").count(), 2, "{text}");
}
