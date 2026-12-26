//! The target rate. These tests have a file of their own, because the files run one after the
//! other, and a test at full speed beside them would take the time they need.

mod common;

use common::{RunningServer, number, run_json};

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
