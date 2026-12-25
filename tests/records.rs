//! Saved results, their comparison, and the monitor's CSV file.

mod common;

use std::fs;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use common::{RunningServer, assert_success, client_command, run_program, stderr, stdout, wait_for_exit};

const DIRECTORY_VARIABLE: &str = "GALE_SPEED_DATA_DIR";

/// A place for the files of one test, removed with it.
struct Workspace(PathBuf);

impl Workspace {
    fn new(name: &str) -> Self {
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{name}-{}", std::process::id()));
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn file(&self, name: &str) -> String {
        self.0.join(name).to_str().unwrap().to_owned()
    }

    fn run(&self, arguments: &[&str]) -> Output {
        let mut command = Command::new(env!("CARGO_BIN_EXE_gale-speed"));
        command.args(arguments).env(DIRECTORY_VARIABLE, &self.0).output().unwrap()
    }

    fn run_client(&self, server: SocketAddr, options: &[&str]) -> Output {
        let options = [options, &["--time", "1", "--direction", "upload"]].concat();
        let mut command = client_command(server, &options);
        wait_for_exit(command.env(DIRECTORY_VARIABLE, &self.0).spawn().unwrap())
    }
}

impl Drop for Workspace {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn monitor(server: SocketAddr, csv: &str, options: &[&str]) -> Output {
    let (host, port) = (server.ip().to_string(), server.port().to_string());
    let arguments = ["monitor", &host, "--port", &port, "--csv", csv, "--time", "1", "--every", "1"];
    run_program(&[&arguments[..], options].concat())
}

#[test]
fn only_results_that_were_to_be_saved_are_listed_and_compared() {
    let workspace = Workspace::new("history");
    let server = RunningServer::start();
    assert!(stdout(&workspace.run(&["history"])).contains("Nothing saved yet"));
    assert_success(&workspace.run_client(server.address, &["--plain"]));
    assert!(stdout(&workspace.run(&["history"])).contains("Nothing saved yet"));

    let saved = workspace.run_client(server.address, &["--save", "--rate", "5M"]);
    assert_success(&saved);
    assert!(stdout(&saved).contains("Saved as "));
    assert!(stderr(&workspace.run(&["compare"])).contains("two saved results are needed"));
    assert_success(&workspace.run_client(server.address, &["--save", "--json", "--rate", "10M"]));

    let history = stdout(&workspace.run(&["history"]));
    assert_eq!(history.lines().count(), 2, "{history}");
    assert!(history.lines().all(|line| line.contains("TCP upload")), "{history}");
    for arguments in [&["compare"][..], &["compare", "1", "2"]] {
        let comparison = workspace.run(arguments);
        assert_success(&comparison);
        let text = stdout(&comparison);
        let speed = text.lines().find(|line| line.contains("TCP upload")).unwrap();
        let change = speed.rsplit("  ").next().unwrap().trim_matches(['+', '%']);
        assert!((80.0..120.0).contains(&change.parse::<f64>().unwrap()), "{text}");
    }
    assert!(stderr(&workspace.run(&["compare", "1", "3"])).contains("number 3"));
}

#[test]
fn a_damaged_result_does_not_hide_the_others() {
    let workspace = Workspace::new("damaged");
    fs::write(workspace.file("20260101T000000Z.json"), "{").unwrap();
    let output = workspace.run(&["history"]);
    assert_success(&output);
    assert!(stdout(&output).contains("is no saved result"));
}

#[test]
fn monitor_appends_rounds_and_keeps_earlier_ones() {
    let workspace = Workspace::new("monitor");
    let csv = workspace.file("line.csv");
    let server = RunningServer::start();
    assert_success(&monitor(server.address, &csv, &["--count", "2", "--udp", "--rate", "1M"]));
    let address = server.address;
    drop(server);
    assert_success(&monitor(address, &csv, &["--count", "1"]));

    let text = fs::read_to_string(&csv).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 4, "{text}");
    assert!(lines[0].starts_with("time,upload_bits_per_second"), "{text}");
    for line in &lines[1..3] {
        let columns: Vec<&str> = line.split(',').collect();
        assert!(columns[1..7].iter().all(|column| column.parse::<f64>().is_ok()), "{line}");
        assert_eq!(columns[7], "");
    }
    assert!(lines[3].contains(",,,,,,\"cannot connect"), "{text}");
}

#[test]
fn monitor_leaves_foreign_files_alone() {
    let workspace = Workspace::new("foreign");
    let path = workspace.file("notes.txt");
    fs::write(&path, "my notes\n").unwrap();
    let output = monitor(SocketAddr::from(([127, 0, 0, 1], 1)), &path, &["--count", "1"]);
    assert_eq!(output.status.code(), Some(1));
    assert!(stderr(&output).contains("other columns"), "{}", stderr(&output));
    assert_eq!(fs::read_to_string(&path).unwrap(), "my notes\n");
}
