use super::*;
use crate::settings::Direction;

fn udp_settings() -> TestSettings {
    TestSettings {
        transport: Transport::Udp(UdpSettings { rate_bps: 10_000_000_000, payload_bytes: 1200 }),
        traffic: Traffic::OneWay(Direction::Download),
        duration_secs: 7,
        omit_secs: 2,
        parallel: 1,
    }
}

fn tcp_settings(tcp: TcpSettings) -> TestSettings {
    TestSettings {
        transport: Transport::Tcp(tcp),
        traffic: Traffic::BothWays,
        parallel: 16,
        ..udp_settings()
    }
}

#[test]
fn request_survives_a_round_trip() {
    let all_set =
        TcpSettings { rate_bps: Some(1 << 40), buffer_bytes: Some(1 << 20), amount_bytes: Some(1 << 39) };
    for settings in [
        udp_settings(),
        TestSettings { traffic: Traffic::OneWay(Direction::Upload), ..udp_settings() },
        tcp_settings(TcpSettings::default()),
        tcp_settings(all_set),
    ] {
        let purpose = Purpose::Test(settings);
        assert_eq!(decode_request(&encode_request(&purpose)), Ok(purpose));
    }
}

#[test]
fn unknown_codes_are_refused() {
    const KIND_OFFSET: usize = 0;
    const TRAFFIC_OFFSET: usize = 1;
    for offset in [KIND_OFFSET, TRAFFIC_OFFSET] {
        let mut message = encode_request(&Purpose::Test(udp_settings()));
        message[offset] = 99;
        assert_eq!(decode_request(&message), Err(Malformed));
    }
}

#[test]
fn checks_survive_a_round_trip() {
    for purpose in [Purpose::Latency { duration_secs: 300 }, Purpose::PathMtu] {
        assert_eq!(decode_request(&encode_request(&purpose)), Ok(purpose));
    }
}

#[test]
fn a_latency_check_has_the_limits_of_a_test() {
    for (duration_secs, is_valid) in [(0, false), (1, true), (300, true), (301, false)] {
        assert_eq!(Purpose::Latency { duration_secs }.is_valid(), is_valid);
    }
}
