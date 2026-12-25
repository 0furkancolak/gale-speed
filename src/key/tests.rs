use super::*;

const TEXT: &str = "only-for-these-tests";

#[test]
fn proof_is_bound_to_key_and_content() {
    let key = Key::new(TEXT).ok().unwrap();
    let other = Key::new("another-test-key-1").ok().unwrap();
    let proof = key.prove(&[b"label", b"content"]);
    assert!(key.accepts(&proof, &[b"label", b"content"]));
    assert!(!key.accepts(&proof, &[b"label", b"changed"]));
    assert!(!other.accepts(&proof, &[b"label", b"content"]));
}

/// Test case 2 of RFC 4231 split into two parts, shows that this really is HMAC-SHA-256.
#[test]
fn matches_the_published_test_vector() {
    let key = Key::from_bytes(b"Jefe").ok().unwrap();
    let proof = key.prove(&[b"what do ya want ", b"for nothing?"]);
    let hex: String = proof.iter().map(|byte| format!("{byte:02x}")).collect();
    assert_eq!(hex, "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843");
}

#[test]
fn surrounding_whitespace_is_ignored_and_short_keys_are_refused() {
    let key = Key::new(&format!(" {TEXT}\n")).ok().unwrap();
    assert!(Key::new(TEXT).ok().unwrap().accepts(&key.prove(&[b"x"]), &[b"x"]));
    assert!(Key::new("short").is_err());
    assert!(Key::new("                    ").is_err());
}
