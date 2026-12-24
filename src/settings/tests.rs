use super::*;

fn udp_test(rate_bps: u64, payload_bytes: u16) -> TestSettings {
    TestSettings {
        transport: Transport::Udp(UdpSettings { rate_bps, payload_bytes }),
        direction: Direction::Upload,
        duration_secs: 1,
    }
}

fn tcp_test(duration_secs: u16) -> TestSettings {
    TestSettings { transport: Transport::Tcp, direction: Direction::Upload, duration_secs }
}

#[test]
fn accepts_values_on_the_limits() {
    for settings in [tcp_test(1), tcp_test(300), udp_test(10_000, 64), udp_test(10_000_000_000, 8972)] {
        assert_eq!(settings.validate(), Ok(()));
    }
}

#[test]
fn rejects_values_outside_the_limits() {
    for settings in [
        tcp_test(0),
        tcp_test(301),
        udp_test(9_999, 1200),
        udp_test(10_000_000_001, 1200),
        udp_test(1_000_000, 63),
        udp_test(1_000_000, 8973),
    ] {
        assert!(settings.validate().is_err(), "{settings:?}");
    }
}
