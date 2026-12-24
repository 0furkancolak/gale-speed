use super::*;

#[test]
fn packets_are_spread_evenly_at_the_target_rate() {
    let pacing = Pacing::new(&UdpSettings { rate_bps: 8_000_000, payload_bytes: 1000 });
    assert_eq!(pacing.send_offset(0), Duration::ZERO);
    assert_eq!(pacing.send_offset(1), Duration::from_millis(1));
    assert_eq!(pacing.send_offset(1000), Duration::from_secs(1));
}
