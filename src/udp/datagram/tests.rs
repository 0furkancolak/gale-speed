use super::*;

const TOKEN: u64 = 7;

#[test]
fn data_survives_a_round_trip_and_has_the_payload_size() {
    let mut writer = DatagramWriter::new(TOKEN, 64);
    let sent_at = Duration::from_micros(1234);
    let bytes = writer.data(9, sent_at);
    assert_eq!(bytes.len(), 64);
    let expected = Packet { sequence: 9, sent_at };
    assert_eq!(decode(bytes, TOKEN), Some(Datagram::Data(expected)));
}

#[test]
fn hello_survives_a_round_trip() {
    assert_eq!(decode(&hello(TOKEN), TOKEN), Some(Datagram::Hello));
}

#[test]
fn warmup_has_the_payload_size_and_is_not_data() {
    let mut writer = DatagramWriter::new(TOKEN, 64);
    assert_eq!(writer.warmup().len(), 64);
    assert_eq!(decode(writer.warmup(), TOKEN), Some(Datagram::Warmup));
}

#[test]
fn foreign_token_is_ignored() {
    assert_eq!(decode(&hello(TOKEN), TOKEN + 1), None);
}

#[test]
fn damaged_datagrams_are_ignored() {
    let data = DatagramWriter::new(TOKEN, 64).data(1, Duration::ZERO).to_vec();
    assert_eq!(decode(&[], TOKEN), None);
    assert_eq!(decode(&data[..20], TOKEN), None);

    let mut unknown_kind = hello(TOKEN);
    unknown_kind.pop();
    unknown_kind.push(99);
    assert_eq!(decode(&unknown_kind, TOKEN), None);
}

#[test]
fn absurd_sequence_number_is_ignored() {
    let mut writer = DatagramWriter::new(TOKEN, 64);
    assert_eq!(decode(writer.data(u64::MAX, Duration::ZERO), TOKEN), None);
}
