use super::*;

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
        Message::StreamReport { direction: Direction::Upload, index: 15, bytes: 123 },
        Message::PacketCount { direction, packets: 100 },
        Message::UdpReport { direction, report: udp_report() },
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
    let mut message = Message::PacketCount { direction: Direction::Upload, packets: 1 }.encode();
    message[1] = 0;
    assert_eq!(Message::decode(&message), Err(Malformed));
}

#[test]
fn absurd_numbers_do_not_overflow() {
    let report = UdpReport { received: u64::MAX, lost: u64::MAX, ..udp_report() };
    assert_eq!(report.sent(), u64::MAX);
}
