use super::*;

const VERSION_OFFSET: usize = MAGIC.len();

fn udp_settings() -> TestSettings {
    TestSettings {
        transport: Transport::Udp(UdpSettings { rate_bps: 10_000_000_000, payload_bytes: 1200 }),
        traffic: Traffic::OneWay(Direction::Download),
        duration_secs: 7,
        omit_secs: 2,
        parallel: 1,
    }
}

fn tcp_settings() -> TestSettings {
    TestSettings { transport: Transport::Tcp, traffic: Traffic::BothWays, parallel: 16, ..udp_settings() }
}

#[test]
fn request_survives_a_round_trip() {
    let upload = TestSettings { traffic: Traffic::OneWay(Direction::Upload), ..udp_settings() };
    for settings in [udp_settings(), tcp_settings(), upload] {
        let message = encode_request(&settings);
        assert_eq!(message.len(), OPENING_LENGTH);
        assert_eq!(decode_opening(&message), Ok(Opening::Test(settings)));
    }
}

#[test]
fn join_survives_a_round_trip() {
    let join = Join { token: u64::MAX - 1, direction: Direction::Download, index: 3 };
    let message = encode_join(&join);
    assert_eq!(message.len(), OPENING_LENGTH);
    assert_eq!(decode_opening(&message), Ok(Opening::Join(join)));
}

#[test]
fn request_with_foreign_magic_is_invalid() {
    assert_eq!(decode_opening(b"GET / HTTP/1.1\r\nHost"), Err(Rejection::InvalidRequest));
}

#[test]
fn request_of_another_version_is_named_as_such() {
    for version in [VERSION - 1, VERSION + 1] {
        let mut message = encode_request(&udp_settings());
        message[VERSION_OFFSET] = version;
        assert_eq!(decode_opening(&message), Err(Rejection::UnsupportedVersion));
    }
}

#[test]
fn request_outside_the_limits_is_invalid() {
    for settings in [
        TestSettings { duration_secs: u16::MAX, ..udp_settings() },
        TestSettings { omit_secs: u8::MAX, ..udp_settings() },
        TestSettings { parallel: u8::MAX, ..tcp_settings() },
    ] {
        assert_eq!(decode_opening(&encode_request(&settings)), Err(Rejection::InvalidRequest));
    }
}

#[test]
fn truncated_request_is_invalid() {
    let message = encode_request(&udp_settings());
    assert_eq!(decode_opening(&message[..OPENING_LENGTH - 1]), Err(Rejection::InvalidRequest));
}

#[test]
fn response_survives_a_round_trip() {
    for response in [
        Response::Accepted { token: 42 },
        Response::Rejected(Rejection::Busy),
        Response::Rejected(Rejection::InvalidRequest),
        Response::Rejected(Rejection::UnsupportedVersion),
        Response::Rejected(Rejection::UdpUnavailable),
    ] {
        let message = encode_response(response).try_into().unwrap();
        assert_eq!(decode_response(&message).unwrap(), response);
    }
}

#[test]
fn response_of_another_service_is_refused() {
    assert!(matches!(decode_response(b"SSH-2.0-OpenSS"), Err(Error::InvalidMessage(_))));
}
