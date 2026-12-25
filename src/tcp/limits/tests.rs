use super::*;

const LONGEST: usize = 1000;

#[test]
fn without_settings_nothing_is_limited() {
    let limits = StreamLimits::new(TcpSettings::default(), 1, 0);
    assert!(!limits.is_complete(u64::MAX));
    assert_eq!(limits.chunk_length(LONGEST), LONGEST);
    assert_eq!(limits.next_length(u64::MAX, LONGEST), LONGEST);
    assert_eq!(limits.send_offset(u64::MAX), Duration::ZERO);
}

#[test]
fn streams_share_the_rate() {
    let settings = TcpSettings { rate_bps: Some(80_000), ..TcpSettings::default() };
    let limits = StreamLimits::new(settings, 2, 0);
    assert_eq!(limits.send_offset(5000), Duration::from_secs(1));
    assert_eq!(limits.chunk_length(LONGEST), 100);
}

#[test]
fn a_stream_sends_exactly_its_part_of_the_amount() {
    let settings = TcpSettings { amount_bytes: Some(2501), ..TcpSettings::default() };
    let limits = StreamLimits::new(settings, 2, 0);
    assert_eq!(limits.next_length(0, LONGEST), LONGEST);
    assert_eq!(limits.next_length(1000, LONGEST), 251);
    assert!(!limits.is_complete(1250));
    assert!(limits.is_complete(1251));
}
