use super::*;

const MILLI: Duration = Duration::from_millis(1);

#[test]
fn tcp_streams_add_up_over_the_longest_time() {
    let fast = TcpReport { arrived: 10, timed: 8, elapsed: MILLI };
    let slow = TcpReport { arrived: 5, timed: 4, elapsed: MILLI * 3 };
    let expected = TcpReport { arrived: 15, timed: 12, elapsed: MILLI * 3 };
    assert_eq!(total_tcp(&[fast, slow]), expected);
}

#[test]
fn udp_counts_add_up_and_jitter_is_averaged() {
    let one = UdpReport { received: 3, lost: 1, jitter: MILLI, ..UdpReport::default() };
    let other = UdpReport { received: 4, lost: 2, jitter: MILLI * 3, ..UdpReport::default() };
    let total = total_udp(&[one, other]);
    assert_eq!((total.received, total.lost, total.jitter), (7, 3, MILLI * 2));
}

#[test]
fn a_missing_counter_makes_the_total_unknown() {
    let known = SenderStats { retransmits: Some(2), round_trip: Some(MILLI) };
    let total = total_senders(&[known, known]);
    assert_eq!((total.retransmits, total.round_trip), (Some(4), Some(MILLI)));
    assert_eq!(total_senders(&[known, SenderStats::default()]), SenderStats::default());
}

#[test]
fn directions_are_kept_apart() {
    let mut results = Results::default();
    let report = |arrived| TcpReport { arrived, ..TcpReport::default() };
    results.tcp.insert((Direction::Upload, 0), report(1));
    results.tcp.insert((Direction::Download, 0), report(2));
    assert_eq!(results.tcp_streams(Direction::Download), [report(2)]);
}
