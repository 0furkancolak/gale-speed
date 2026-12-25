//! Parallel streams, both directions at once, latency, omitted seconds, JSON and IPv6.

mod common;

use std::net::TcpListener;

use common::{RunningServer, assert_success, run_client, stderr, stdout};
use serde_json::Value;

fn run_json(server: &RunningServer, options: &[&str]) -> Value {
    let output = run_client(server.address, &[options, &["--json"]].concat());
    assert_success(&output);
    serde_json::from_slice(&output.stdout).unwrap()
}

fn number(value: &Value) -> f64 {
    value.as_f64().unwrap_or_else(|| panic!("not a number: {value}"))
}

fn assert_plausible_latency(latency: &Value) {
    assert!(number(&latency["samples"]) >= 5.0, "{latency}");
    assert!(number(&latency["min_ms"]) <= number(&latency["average_ms"]), "{latency}");
    assert!(number(&latency["min_ms"]) <= number(&latency["p95_ms"]), "{latency}");
    assert!(number(&latency["variation_ms"]) >= 0.0, "{latency}");
}

#[test]
fn parallel_streams_are_reported_one_by_one_and_in_total() {
    let server = RunningServer::start();
    for direction in ["upload", "download"] {
        let result = run_json(&server, &["--parallel", "4", "--duration", "1", "--direction", direction]);
        let test = &result["tests"][0];
        assert_eq!(test["parallel"], 4);
        let streams = test[direction]["streams"].as_array().unwrap();
        assert_eq!(streams.len(), 4);
        let sum: u64 = streams.iter().map(|stream| stream["bytes"].as_u64().unwrap()).sum();
        assert!(sum > 0);
        assert_eq!(test[direction]["bytes"].as_u64().unwrap(), sum);
    }
}

#[test]
fn parallel_streams_appear_in_the_text_output() {
    let server = RunningServer::start();
    let output = run_client(server.address, &["--parallel", "3", "--duration", "1", "--direction", "upload"]);
    assert_success(&output);
    let text = stdout(&output);
    for label in ["Stream 1:", "Stream 2:", "Stream 3:", "Summary:"] {
        assert_eq!(text.matches(label).count(), 1, "{text}");
    }
}

#[test]
fn both_directions_run_at_the_same_time() {
    let server = RunningServer::start();
    for transport in [&[][..], &["--udp", "--rate", "1M"][..]] {
        let options = [&["--direction", "both", "--duration", "2"][..], transport].concat();
        let start = std::time::Instant::now();
        let result = run_json(&server, &options);
        assert!(start.elapsed().as_secs_f64() < 3.9, "the directions ran one after the other");
        assert_eq!(result["tests"].as_array().unwrap().len(), 1);
        let test = &result["tests"][0];
        assert_eq!(test["direction"], "both");
        for direction in ["upload", "download"] {
            assert!(number(&test[direction]["bits_per_second"]) > 500_000.0, "{test}");
        }
    }
}

#[test]
fn directions_run_one_after_the_other_by_default() {
    let server = RunningServer::start();
    let result = run_json(&server, &["--duration", "1"]);
    let tests = result["tests"].as_array().unwrap();
    assert_eq!(tests.len(), 2);
    assert_eq!((&tests[0]["direction"], &tests[1]["direction"]), (&"upload".into(), &"download".into()));
}

#[test]
fn latency_is_measured_idle_and_under_load() {
    let server = RunningServer::start();
    for transport in [&[][..], &["--udp", "--rate", "1M"][..]] {
        let options = [&["--direction", "download", "--duration", "2"][..], transport].concat();
        let test = &run_json(&server, &options)["tests"][0];
        assert_plausible_latency(&test["latency"]["idle"]);
        assert_plausible_latency(&test["latency"]["loaded"]);
    }
    let output = run_client(server.address, &["--duration", "1", "--direction", "upload"]);
    let text = stdout(&output);
    assert!(text.contains("Latency idle:") && text.contains("Latency under load:"), "{text}");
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
fn omit_applies_to_tcp_as_well() {
    let server = RunningServer::start();
    let test = &run_json(&server, &["--omit", "1", "--duration", "1", "--direction", "download"])["tests"][0];
    let intervals = test["intervals"].as_array().unwrap();
    let total: f64 = intervals.iter().map(|interval| number(&interval["bytes"])).sum();
    assert_eq!(intervals.len(), 2);
    assert!(number(&test["download"]["bytes"]) < 0.9 * total, "{test}");
}

#[test]
fn json_failure_is_json_too() {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap();
    drop(listener);
    let output = run_client(address, &["--json"]);
    assert_eq!(output.status.code(), Some(1));
    let result: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(result["error"].as_str().unwrap().contains("cannot connect"));
    assert!(stderr(&output).contains("cannot connect"));
}

/// Hosted CI must have IPv6 on loopback, so the test cannot pass there by skipping.
#[test]
fn works_over_ipv6() {
    if TcpListener::bind("[::1]:0").is_err() && std::env::var_os("GITHUB_ACTIONS").is_none() {
        eprintln!("skipped: this machine has no IPv6");
        return;
    }
    let server = RunningServer::start_on("::1");
    for options in [&["--parallel", "2"][..], &["--udp", "--rate", "1M"]] {
        let result = run_json(&server, &[options, &["--duration", "1", "--direction", "both"]].concat());
        assert!(number(&result["tests"][0]["upload"]["bytes"]) > 0.0);
        assert!(number(&result["tests"][0]["download"]["bytes"]) > 0.0);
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
fn an_amount_that_does_not_fit_the_time_is_reported_as_such() {
    let server = RunningServer::start();
    let options = ["--bytes", "10M", "--rate", "1M", "--time", "1", "--direction", "download"];
    let output = run_client(server.address, &options);
    assert_success(&output);
    assert!(stdout(&output).contains("time ran out"), "{}", stdout(&output));
}

#[test]
fn the_system_tells_retransmissions_and_round_trip_time() {
    let server = RunningServer::start();
    let test = &run_json(&server, &["--duration", "1", "--direction", "both"])["tests"][0];
    for direction in ["upload", "download"] {
        assert!(test[direction]["retransmits"].is_u64(), "{test}");
        assert!(number(&test[direction]["rtt_ms"]) > 0.0, "{test}");
    }
}

#[test]
fn a_small_buffer_is_accepted() {
    let server = RunningServer::start();
    let test = &run_json(&server, &["--buffer", "16K", "--duration", "1", "--direction", "both"])["tests"][0];
    assert_eq!(test["buffer_bytes"], 16_000);
    assert!(number(&test["download"]["bytes"]) > 0.0);
}
