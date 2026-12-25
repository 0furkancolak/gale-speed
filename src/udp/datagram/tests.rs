use super::*;

const TOKEN: u64 = 7;
const TOKEN_LENGTH: usize = size_of::<u64>();
const STREAM: u8 = 3;

#[test]
fn data_survives_a_round_trip_and_has_the_payload_size() {
    let mut writer = DatagramWriter::new(TOKEN, STREAM, 64);
    let sent_at = Duration::from_micros(1234);
    let bytes = writer.data(9, sent_at);
    assert_eq!(bytes.len(), 64);
    let expected = Packet { sequence: 9, sent_at };
    assert_eq!(decode(bytes, TOKEN), Some((STREAM, Datagram::Data(expected))));
}

#[test]
fn hello_survives_a_round_trip() {
    assert_eq!(decode(&hello(TOKEN, STREAM), TOKEN), Some((STREAM, Datagram::Hello)));
}

#[test]
fn warmup_has_the_payload_size_and_is_not_data() {
    let mut writer = DatagramWriter::new(TOKEN, STREAM, 64);
    assert_eq!(writer.warmup().len(), 64);
    assert_eq!(decode(writer.warmup(), TOKEN), Some((STREAM, Datagram::Warmup)));
}

#[test]
fn foreign_token_is_ignored() {
    assert_eq!(decode(&hello(TOKEN, STREAM), TOKEN + 1), None);
}

#[test]
fn damaged_datagrams_are_ignored() {
    let data = DatagramWriter::new(TOKEN, STREAM, 64).data(1, Duration::ZERO).to_vec();
    assert_eq!(decode(&[], TOKEN), None);
    assert_eq!(decode(&data[..20], TOKEN), None);

    let mut unknown_kind = hello(TOKEN, STREAM);
    unknown_kind[TOKEN_LENGTH] = 99;
    assert_eq!(decode(&unknown_kind, TOKEN), None);
}

#[test]
fn absurd_sequence_number_is_ignored() {
    let mut writer = DatagramWriter::new(TOKEN, STREAM, 64);
    assert_eq!(decode(writer.data(u64::MAX, Duration::ZERO), TOKEN), None);
}

#[test]
fn probes_have_the_wanted_size_and_short_answers() {
    let (sent, answer) = (probe(TOKEN, 5, 1472), probe_reply(TOKEN, 5));
    assert_eq!(sent.len(), 1472);
    assert!(answer.len() < 64);
    assert_eq!(decode(&sent, TOKEN), Some((NO_STREAM, Datagram::Probe(5))));
    assert_eq!(decode(&answer, TOKEN), Some((NO_STREAM, Datagram::ProbeReply(5))));
}
