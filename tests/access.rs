//! The shared key, the queue and the limits a server sets.

mod common;

use std::fs;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::path::PathBuf;
use std::process::{Command, Output};
use std::thread;
use std::time::Duration;

use common::{
    RunningServer, accept_client, assert_success, client_command, request, request_with_proof, run_client,
    stderr, stdout, tcp_upload, wait_for_exit,
};
use gale_speed::key::KEY_VARIABLE;
use gale_speed::protocol::{Access, Rejection, Response};

const KEY: &str = "only-for-these-tests";
const OTHER_KEY: &str = "another-key-for-tests";
/// Nobody listens there.
const NOWHERE: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 1);
const SHORT_UPLOAD: [&str; 4] = ["--duration", "1", "--direction", "upload"];

/// A file in the test's own directory that is removed with the test.
struct KeyFile(PathBuf);

impl KeyFile {
    fn new(name: &str, key: &str) -> Self {
        let file = Self::with_default_access(name, key);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            const OWNER_ONLY: u32 = 0o600;
            fs::set_permissions(&file.0, fs::Permissions::from_mode(OWNER_ONLY)).unwrap();
        }
        file
    }

    fn with_default_access(name: &str, key: &str) -> Self {
        let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{}", std::process::id()));
        fs::write(&path, key).unwrap();
        Self(path)
    }

    fn path(&self) -> &str {
        self.0.to_str().unwrap()
    }
}

impl Drop for KeyFile {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

/// For a server that refuses to start.
fn start_server_with_key_file(file: &KeyFile) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_gale-speed"));
    command.args(["server", "--port", "0", "--key-file", file.path()]).output().unwrap()
}

fn run_with_key(server: SocketAddr, key: &str) -> Output {
    let mut command = client_command(server, &SHORT_UPLOAD);
    wait_for_exit(command.env(KEY_VARIABLE, key).spawn().unwrap())
}

fn assert_fails_with(output: &Output, expected: &str) {
    assert_eq!(output.status.code(), Some(1));
    let text = stderr(output);
    assert!(text.contains(expected), "{text}");
    assert!(!text.contains(KEY) && !text.contains(OTHER_KEY), "{text}");
}

#[test]
fn only_clients_with_the_right_key_may_test() {
    let file = KeyFile::new("right-key", KEY);
    let server = RunningServer::start_with_options(&["--key-file", file.path()]);
    assert_success(&run_with_key(server.address, KEY));
    let with_file = [&SHORT_UPLOAD[..], &["--key-file", file.path()]].concat();
    assert_success(&run_client(server.address, &with_file));
    assert_fails_with(&run_with_key(server.address, OTHER_KEY), "needs a key");
    assert_fails_with(&run_client(server.address, &SHORT_UPLOAD), "needs a key");
}

#[test]
fn a_made_up_proof_is_refused() {
    let file = KeyFile::new("made-up", KEY);
    let server = RunningServer::start_with_options(&["--key-file", file.path()]);
    let response = request_with_proof(&server.connect(), &tcp_upload(1), [7; 32]);
    assert_eq!(response, Response::Rejected(Rejection::WrongKey));
}

#[test]
fn a_client_with_a_key_does_not_trust_an_open_server() {
    let server = RunningServer::start();
    assert_fails_with(&run_with_key(server.address, KEY), "does not ask for one");
}

#[test]
fn unusable_key_files_are_refused_before_anything_is_sent() {
    let short = KeyFile::new("short", "short");
    for (path, expected) in [(short.path(), "at least 16"), ("/nonexistent", "/nonexistent")] {
        assert_fails_with(&run_client(NOWHERE, &["--key-file", path]), expected);
    }
    let mut command = client_command(NOWHERE, &["--key-file", short.path()]);
    let output = wait_for_exit(command.env(KEY_VARIABLE, KEY).spawn().unwrap());
    assert_fails_with(&output, "not both");
    assert_fails_with(&start_server_with_key_file(&short), "at least 16");
}

#[cfg(unix)]
#[test]
fn a_key_file_open_to_others_is_refused() {
    use std::os::unix::fs::PermissionsExt;
    let readable = KeyFile::with_default_access("readable", KEY);
    fs::set_permissions(&readable.0, fs::Permissions::from_mode(0o644)).unwrap();
    assert_fails_with(&run_client(NOWHERE, &["--key-file", readable.path()]), "chmod 600");
    assert_fails_with(&start_server_with_key_file(&readable), "chmod 600");
}

#[test]
fn waiting_clients_learn_their_place_and_are_served_in_order() {
    let server = RunningServer::start();
    let address = server.address;
    let start = |duration| {
        let options = ["--direction", "upload", "--duration", duration];
        let client = client_command(address, &options).spawn().unwrap();
        thread::sleep(Duration::from_millis(500));
        client
    };
    let (running, second, third) = (start("4"), start("1"), start("1"));
    let (second, third) = (wait_for_exit(second), wait_for_exit(third));
    assert_success(&wait_for_exit(running));
    for (output, places) in [(second, &["place 1"][..]), (third, &["place 2", "place 1"][..])] {
        assert_success(&output);
        let text = stdout(&output);
        let waiting: Vec<&str> = text.lines().filter(|line| line.starts_with("Waiting")).collect();
        assert_eq!(waiting.len(), places.len(), "{text}");
        assert!(waiting.iter().zip(places).all(|(line, place)| line.contains(place)), "{text}");
    }
}

#[test]
fn a_client_that_leaves_the_queue_does_not_block_it() {
    let mut server = RunningServer::start();
    let mut running = client_command(server.address, &["--duration", "300"]).spawn().unwrap();
    thread::sleep(Duration::from_millis(500));
    let mut waiting = client_command(server.address, &[]).spawn().unwrap();
    thread::sleep(Duration::from_millis(500));
    waiting.kill().unwrap();
    waiting.wait().unwrap();
    running.kill().unwrap();
    running.wait().unwrap();
    server.assert_serves_a_test();
}

#[test]
fn a_server_can_limit_the_length_of_a_test() {
    let server = RunningServer::start_with_options(&["--max-duration", "2"]);
    let refused = run_client(server.address, &["--duration", "2", "--omit", "1"]);
    assert_fails_with(&refused, "2 seconds");
    assert_eq!(request(&server.connect(), &tcp_upload(3)), Response::Rejected(Rejection::TooLong(2)));
    assert_success(&run_client(server.address, &["--duration", "2", "--direction", "upload"]));
}

/// The fake server asks for a key and then accepts without knowing it.
#[test]
fn a_server_that_cannot_prove_the_key_is_refused() {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    thread::spawn(move || {
        let stream = listener.accept().unwrap().0;
        accept_client(&stream, Access::KeyRequired, 1);
        thread::sleep(Duration::from_secs(2));
    });
    assert_fails_with(&run_with_key(address, KEY), "could not prove");
}
