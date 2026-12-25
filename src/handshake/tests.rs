use super::*;

const TOKEN: u64 = 9;

fn key(text: &str) -> Key {
    Key::new(text).ok().unwrap()
}

fn transcript() -> Transcript {
    Transcript {
        server_nonce: [1; NONCE_LENGTH],
        client_nonce: [2; NONCE_LENGTH],
        request: [3; REQUEST_LENGTH],
    }
}

#[test]
fn both_sides_accept_each_other_with_the_same_key() {
    let (key, transcript) = (key("only-for-these-tests"), transcript());
    assert!(transcript.is_from_client_with(&key, &transcript.client_proof(&key)));
    assert!(transcript.is_from_server_with(&key, TOKEN, &transcript.server_proof(&key, TOKEN)));
}

#[test]
fn another_key_is_refused() {
    let (right, wrong) = (key("only-for-these-tests"), key("another-key-for-tests"));
    let proof = transcript().client_proof(&wrong);
    assert!(!transcript().is_from_client_with(&right, &proof));
}

#[test]
fn a_proof_is_useless_in_any_other_handshake() {
    let key = key("only-for-these-tests");
    let proof = transcript().client_proof(&key);
    let replayed = Transcript { server_nonce: [9; NONCE_LENGTH], ..transcript() };
    let changed = Transcript { request: [9; REQUEST_LENGTH], ..transcript() };
    assert!(!replayed.is_from_client_with(&key, &proof));
    assert!(!changed.is_from_client_with(&key, &proof));
}

#[test]
fn a_client_proof_cannot_be_reflected_as_a_server_proof() {
    let (key, transcript) = (key("only-for-these-tests"), transcript());
    assert!(!transcript.is_from_server_with(&key, TOKEN, &transcript.client_proof(&key)));
    assert!(!transcript.is_from_server_with(&key, TOKEN + 1, &transcript.server_proof(&key, TOKEN)));
}
