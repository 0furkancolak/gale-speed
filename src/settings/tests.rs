use super::*;

fn tcp_test(duration_secs: u16) -> TestSettings {
    TestSettings {
        transport: Transport::Tcp,
        traffic: Traffic::OneWay(Direction::Upload),
        duration_secs,
        omit_secs: 0,
        parallel: 1,
    }
}

fn udp_test(rate_bps: u64, payload_bytes: u16) -> TestSettings {
    TestSettings { transport: Transport::Udp(UdpSettings { rate_bps, payload_bytes }), ..tcp_test(1) }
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
        TestSettings { omit_secs: 61, ..tcp_test(1) },
        TestSettings { parallel: 0, ..tcp_test(1) },
        TestSettings { parallel: 17, ..tcp_test(1) },
        TestSettings { parallel: 2, ..udp_test(1_000_000, 1200) },
        udp_test(9_999, 1200),
        udp_test(10_000_000_001, 1200),
        udp_test(1_000_000, 63),
        udp_test(1_000_000, 8973),
    ] {
        assert!(settings.validate().is_err(), "{settings:?}");
    }
}

#[test]
fn omitted_time_is_added_to_the_measured_time() {
    let settings = TestSettings { omit_secs: 2, ..tcp_test(5) };
    assert_eq!(settings.duration(), Duration::from_secs(5));
    assert_eq!(settings.total(), Duration::from_secs(7));
}
