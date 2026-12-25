use super::*;
use crate::settings::{TcpSettings, Traffic, UdpSettings};

const TICK: Duration = Duration::from_secs(1);

fn settings(transport: Transport, traffic: Traffic) -> TestSettings {
    TestSettings { transport, traffic, duration_secs: 60, omit_secs: 0, parallel: 1 }
}

fn udp(rate_bps: u64, payload_bytes: u16) -> Transport {
    Transport::Udp(UdpSettings { rate_bps, payload_bytes })
}

/// Checks a server once per second and returns the second in which it gives up.
fn seconds_until_stalled(
    settings: TestSettings,
    mut act: impl FnMut(&[Flow], &mut Watchdog, Instant),
) -> u32 {
    let flows: Vec<Flow> = settings
        .traffic
        .directions()
        .iter()
        .map(|&direction| Flow::new(direction, Side::Server, &settings))
        .collect();
    let start = Instant::now();
    let mut watchdog = Watchdog::new(&settings, Side::Server, &flows, start);
    for second in 1.. {
        let now = start + TICK * second;
        act(&flows, &mut watchdog, now);
        if watchdog.check(&flows, now).is_err() || second > 100 {
            return second;
        }
    }
    unreachable!()
}

const TCP: Transport = Transport::Tcp(TcpSettings { rate_bps: None, buffer_bytes: None, amount_bytes: None });
const NEVER: u32 = 101;
const UPLOAD: Traffic = Traffic::OneWay(Direction::Upload);
const DOWNLOAD: Traffic = Traffic::OneWay(Direction::Download);

#[test]
fn silent_tcp_client_is_stuck_after_the_limit() {
    assert_eq!(seconds_until_stalled(settings(TCP, UPLOAD), |_, _, _| {}), 6);
    assert_eq!(seconds_until_stalled(settings(TCP, DOWNLOAD), |_, _, _| {}), 6);
}

#[test]
fn moving_data_keeps_the_test_alive() {
    let seconds = seconds_until_stalled(settings(TCP, UPLOAD), |flows, _, _| {
        flows[0].add_bytes(LEAST_PROGRESS_BYTES as usize);
    });
    assert_eq!(seconds, NEVER);
}

#[test]
fn dripping_single_bytes_is_not_progress() {
    let seconds = seconds_until_stalled(settings(TCP, UPLOAD), |flows, _, _| flows[0].add_bytes(1));
    assert_eq!(seconds, 6);
}

#[test]
fn one_moving_direction_does_not_hide_a_stuck_one() {
    let seconds = seconds_until_stalled(settings(TCP, Traffic::BothWays), |flows, _, _| {
        flows[1].add_bytes(1_000_000);
    });
    assert_eq!(seconds, 6);
}

#[test]
fn udp_download_depends_on_messages_from_the_client() {
    let download = settings(udp(1_000_000, 1000), DOWNLOAD);
    let send_data = |flows: &[Flow], _: &mut Watchdog, _: Instant| flows[0].add_bytes(100_000);
    assert_eq!(seconds_until_stalled(download, send_data), 6);
    let alive = seconds_until_stalled(download, |flows, watchdog, now| {
        flows[0].add_bytes(100_000);
        watchdog.note_message(now);
    });
    assert_eq!(alive, NEVER);
}

#[test]
fn slow_udp_gets_time_for_several_packets() {
    // One packet takes about 7.2 seconds, so the limit is 5 + 3 * 7.2.
    assert_eq!(seconds_until_stalled(settings(udp(10_000, 8972), UPLOAD), |_, _, _| {}), 27);
}

#[test]
fn time_after_the_test_is_not_watched() {
    let short = TestSettings { duration_secs: 3, ..settings(TCP, UPLOAD) };
    assert_eq!(seconds_until_stalled(short, |_, _, _| {}), NEVER);
}

#[test]
fn a_finished_amount_still_needs_messages() {
    let amount = Transport::Tcp(TcpSettings { amount_bytes: Some(1), ..TcpSettings::default() });
    let finish = |flows: &[Flow]| {
        if !flows[0].has_ended_early() {
            flows[0].finish_stream();
        }
    };
    let silent = seconds_until_stalled(settings(amount, DOWNLOAD), |flows, _, _| finish(flows));
    assert_eq!(silent, 6);
    let alive = seconds_until_stalled(settings(amount, DOWNLOAD), |flows, watchdog, now| {
        finish(flows);
        watchdog.note_message(now);
    });
    assert_eq!(alive, NEVER);
}
