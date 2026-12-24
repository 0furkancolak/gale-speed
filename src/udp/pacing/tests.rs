use super::*;

const TWO_SECONDS: Duration = Duration::from_secs(2);

fn pacing(rate_bps: u64, payload_bytes: u16) -> Pacing {
    Pacing::new(&UdpSettings { rate_bps, payload_bytes }, TWO_SECONDS)
}

#[test]
fn packets_are_spread_evenly_at_the_target_rate() {
    let pacing = pacing(8_000_000, 1000);
    assert_eq!(pacing.send_offset(0), Some(Duration::ZERO));
    assert_eq!(pacing.send_offset(1), Some(Duration::from_millis(1)));
    assert_eq!(pacing.send_offset(1000), Some(Duration::from_secs(1)));
}

#[test]
fn stops_when_the_target_is_used_up() {
    let pacing = pacing(8_000_000, 1000);
    assert!(pacing.send_offset(1999).is_some());
    assert_eq!(pacing.send_offset(2000), None);
}

#[test]
fn partial_packet_is_not_rounded_up() {
    // 20 000 bits hold two packets of 9600 bits, not three.
    let pacing = pacing(10_000, 1200);
    assert!(pacing.send_offset(1).is_some());
    assert_eq!(pacing.send_offset(2), None);
}

#[test]
fn one_packet_is_sent_even_when_the_target_is_too_low() {
    let pacing = pacing(10_000, 8972);
    assert_eq!(pacing.send_offset(0), Some(Duration::ZERO));
    assert_eq!(pacing.send_offset(1), None);
}
