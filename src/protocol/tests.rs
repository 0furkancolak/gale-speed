use super::*;

fn udp_settings() -> TestSettings {
    TestSettings {
        transport: Transport::Udp(UdpSettings { rate_bps: 5_000_000, payload_bytes: 1200 }),
        direction: Direction::Download,
        duration_secs: 7,
    }
}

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
fn request_survives_a_round_trip() {
    let tcp = TestSettings { transport: Transport::Tcp, direction: Direction::Upload, duration_secs: 10 };
    for settings in [udp_settings(), tcp] {
        let message = encode_request(&settings);
        assert_eq!(message.len(), REQUEST_LENGTH);
        assert_eq!(decode_request(&message), Ok(settings));
    }
}

#[test]
fn request_with_foreign_magic_is_invalid() {
    assert_eq!(decode_request(b"GET / HTTP/1.1\r\nHost"), Err(Rejection::InvalidRequest));
}

#[test]
fn request_of_another_version_is_named_as_such() {
    let mut message = encode_request(&udp_settings());
    message[MAGIC.len()] = VERSION + 1;
    assert_eq!(decode_request(&message), Err(Rejection::UnsupportedVersion));
}

#[test]
fn request_outside_the_limits_is_invalid() {
    let endless = TestSettings { duration_secs: u16::MAX, ..udp_settings() };
    assert_eq!(decode_request(&encode_request(&endless)), Err(Rejection::InvalidRequest));
}

#[test]
fn truncated_request_is_invalid() {
    let message = encode_request(&udp_settings());
    assert_eq!(decode_request(&message[..REQUEST_LENGTH - 1]), Err(Rejection::InvalidRequest));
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

#[test]
fn reports_survive_a_round_trip() {
    let tcp = TcpReport { bytes: 123, elapsed: Duration::from_millis(1500) };
    assert_eq!(TcpReport::decode(&tcp.encode().try_into().unwrap()).unwrap(), tcp);
    let udp = udp_report();
    assert_eq!(UdpReport::decode(&udp.encode().try_into().unwrap(), 100).unwrap(), udp);
}

#[test]
fn impossible_reports_are_refused() {
    assert!(TcpReport::decode(&[0; TCP_REPORT_LENGTH]).is_err());
    let message = udp_report().encode().try_into().unwrap();
    assert!(UdpReport::decode(&message, 99).is_err());
    assert!(UdpReport::decode(&[0xff; UDP_REPORT_LENGTH], 1).is_err());
}
