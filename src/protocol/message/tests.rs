use super::*;

fn tcp_report() -> TcpReport {
    TcpReport { arrived: 9, timed: 8, elapsed: Duration::from_micros(7) }
}

fn udp_report() -> UdpReport {
    UdpReport {
        received: 90,
        received_bytes: 108_000,
        lost: 10,
        reordered: 3,
        duplicates: 1,
        jitter: Duration::from_micros(250),
    }
}

#[test]
fn every_message_survives_a_round_trip() {
    let direction = Direction::Download;
    for message in [
        Message::Ping(1),
        Message::Pong(u64::MAX),
        Message::Prepare,
        Message::Start,
        Message::StreamReport { direction: Direction::Upload, index: 15, report: tcp_report() },
        Message::StreamSent { direction, index: 1, stats: SenderStats::default() },
        Message::StreamSent {
            direction,
            index: 2,
            stats: SenderStats { retransmits: Some(0), round_trip: Some(Duration::from_micros(80)) },
        },
        Message::PacketCount { direction, index: 3, packets: 100 },
        Message::UdpReport { direction, index: 4, report: udp_report() },
        Message::Abort(AbortReason::UdpBlocked),
        Message::Abort(AbortReason::Stalled),
        Message::Done,
    ] {
        assert_eq!(Message::decode(&message.encode()), Ok(message));
    }
}

#[test]
fn unknown_kind_and_missing_direction_are_malformed() {
    assert_eq!(Message::decode(&[0; MESSAGE_LENGTH]), Err(Malformed));
    assert_eq!(Message::decode(&[0xff; MESSAGE_LENGTH]), Err(Malformed));
    let mut message = Message::PacketCount { direction: Direction::Upload, index: 0, packets: 1 }.encode();
    message[1] = 0;
    assert_eq!(Message::decode(&message), Err(Malformed));
}

#[test]
fn absurd_numbers_do_not_overflow() {
    let report = UdpReport { received: u64::MAX, lost: u64::MAX, ..udp_report() };
    assert_eq!(report.sent(), u64::MAX);
}
