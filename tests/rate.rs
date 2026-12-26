//! The target rate. These tests have a file of their own, because the files run one after the
//! other, and a test at full speed beside them would take the time they need.

mod common;

use common::{RunningServer, assert_success, number, run_client, run_json, stdout};

#[test]
fn tcp_keeps_the_target_rate() {
    let server = RunningServer::start();
    for parallel in ["1", "3"] {
        let options = ["--rate", "20M", "--parallel", parallel, "--duration", "2", "--direction", "both"];
        let test = &run_json(&server, &options)["tests"][0];
        for direction in ["upload", "download"] {
            let speed = number(&test[direction]["bits_per_second"]);
            assert!((18e6..=20.5e6).contains(&speed), "{test}");
        }
    }
}

#[test]
fn a_fixed_amount_arrives_completely_and_ends_the_test() {
    let server = RunningServer::start();
    for direction in ["upload", "download"] {
        let options = ["--bytes", "5000001", "--parallel", "2", "--rate", "40M", "--direction", direction];
        let started = std::time::Instant::now();
        let test = &run_json(&server, &options)["tests"][0];
        assert!(started.elapsed().as_secs() < 10);
        assert_eq!(test[direction]["bytes"], 5_000_001);
        let seconds = number(&test[direction]["seconds"]);
        assert!((0.9..1.5).contains(&seconds), "{test}");
    }
}

#[test]
fn parallel_udp_streams_share_the_rate() {
    let server = RunningServer::start();
    let options = ["--udp", "--parallel", "4", "--rate", "4M", "--payload", "1000", "--duration", "2"];
    let test = &run_json(&server, &[&options[..], &["--direction", "both"]].concat())["tests"][0];
    for direction in ["upload", "download"] {
        let streams = test[direction]["streams"].as_array().unwrap();
        assert_eq!(streams.len(), 4);
        for stream in streams {
            let sent = stream["packets_sent"].as_u64().unwrap();
            assert!((225..=250).contains(&sent), "{test}");
        }
        let sum: u64 = streams.iter().map(|stream| stream["packets_received"].as_u64().unwrap()).sum();
        assert_eq!(test[direction]["packets_received"], sum);
    }
}

#[test]
fn omitted_seconds_are_marked_and_left_out_of_the_result() {
    let server = RunningServer::start();
    let options = ["--omit", "1", "--duration", "2", "--udp", "--rate", "1M", "--payload", "1000"];
    let result = run_json(&server, &[&options[..], &["--direction", "upload"]].concat());
    let test = &result["tests"][0];
    let omitted: Vec<bool> = test["intervals"]
        .as_array()
        .unwrap()
        .iter()
        .map(|interval| interval["omitted"].as_bool().unwrap())
        .collect();
    assert_eq!(omitted, [true, false, false]);
    let sent = test["upload"]["packets_sent"].as_u64().unwrap();
    assert!((225..=250).contains(&sent), "three seconds were counted instead of two: {sent}");
}

#[test]
fn udp_sender_keeps_the_target_rate() {
    let server = RunningServer::start();
    let options = ["--udp", "--rate", "1M", "--payload", "1000", "--duration", "2", "--direction", "upload"];
    let output = run_client(server.address, &options);
    assert_success(&output);
    let text = stdout(&output);
    let sent: u64 = text
        .split_once(" packets (")
        .and_then(|(before, _)| before.rsplit(' ').next())
        .unwrap()
        .parse()
        .unwrap();
    assert!((225..=250).contains(&sent), "{text}");
}
