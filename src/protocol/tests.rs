use super::*;

const VERSION_OFFSET: usize = MAGIC.len();

#[test]
fn test_opening_survives_a_round_trip() {
    let message = encode_test_opening();
    assert_eq!(message.len(), OPENING_LENGTH);
    assert_eq!(decode_opening(&message), Ok(Opening::Test));
}

#[test]
fn join_survives_a_round_trip() {
    let join = Join { token: u64::MAX - 1, direction: Direction::Download, index: 3 };
    let message = encode_join(&join);
    assert_eq!(message.len(), OPENING_LENGTH);
    assert_eq!(decode_opening(&message), Ok(Opening::Join(join)));
}

#[test]
fn opening_with_foreign_magic_is_invalid() {
    assert_eq!(decode_opening(b"GET / HTTP/1.1\r\nHost"), Err(Rejection::InvalidRequest));
}

#[test]
fn opening_of_another_version_is_named_as_such() {
    for version in [VERSION - 1, VERSION + 1] {
        let mut message = encode_test_opening();
        message[VERSION_OFFSET] = version;
        assert_eq!(decode_opening(&message), Err(Rejection::UnsupportedVersion));
    }
}

#[test]
fn truncated_opening_is_invalid() {
    let join = Join { token: 1, direction: Direction::Upload, index: 0 };
    assert_eq!(decode_opening(&encode_join(&join)[..10]), Err(Rejection::InvalidRequest));
}

#[test]
fn response_survives_a_round_trip() {
    for response in [
        Response::Welcome(Access::Open),
        Response::Welcome(Access::KeyRequired),
        Response::Queued { position: 3 },
        Response::Accepted { token: 42 },
        Response::Rejected(Rejection::Busy),
        Response::Rejected(Rejection::InvalidRequest),
        Response::Rejected(Rejection::UnsupportedVersion),
        Response::Rejected(Rejection::UdpUnavailable),
        Response::Rejected(Rejection::WrongKey),
        Response::Rejected(Rejection::TooLong(30)),
    ] {
        let message = encode_response(response).try_into().unwrap();
        assert_eq!(decode_response(&message).unwrap(), response);
    }
}

#[test]
fn response_of_another_service_is_refused() {
    assert!(matches!(decode_response(b"SSH-2.0-OpenSS"), Err(Error::InvalidMessage(_))));
}
