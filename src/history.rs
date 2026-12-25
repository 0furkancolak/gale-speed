//! Reads saved results back, lists them and compares two of them.

use std::io::Write;
use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::cli::{Comparison, HistoryOptions};
use crate::display::print_line;
use crate::error::{Error, Result};
use crate::format;
use crate::storage;

#[cfg(test)]
mod tests;

/// Files may come from elsewhere, so text from them is cut and freed of control characters.
const LONGEST_TEXT: usize = 60;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Unit {
    BitsPerSecond,
    Millis,
    Percent,
}

#[derive(Debug, Clone, PartialEq)]
struct Metric {
    name: String,
    value: f64,
    unit: Unit,
}

struct SavedRun {
    time: String,
    server: String,
    metrics: Vec<Metric>,
}

pub fn list(options: &HistoryOptions, output: &mut dyn Write) -> Result<()> {
    let paths = storage::list()?;
    if paths.is_empty() {
        return print_line(output, "Nothing saved yet. `client --save` saves a result");
    }
    let skipped = paths.len().saturating_sub(options.limit);
    for (path, number) in paths.iter().zip(1..).skip(skipped) {
        // One damaged file must not hide the others.
        let line = match read_run(path) {
            Ok(run) => format!("{number:>4}  {}  {}  {}", run.time, run.server, run.speeds()),
            Err(error) => format!("{number:>4}  {error}"),
        };
        print_line(output, &line)?;
    }
    Ok(())
}

pub fn compare(comparison: &Comparison, output: &mut dyn Write) -> Result<()> {
    let (before, after) = match comparison {
        Comparison::LastTwo => match storage::list()?.as_slice() {
            [.., before, after] => (before.clone(), after.clone()),
            _ => return Err(Error::NoSuchResult("two saved results are needed".to_owned())),
        },
        Comparison::Chosen(before, after) => (find(before)?, find(after)?),
    };
    let (before, after) = (read_run(&before)?, read_run(&after)?);
    print_line(output, &format!("Before: {}  {}", before.time, before.server))?;
    print_line(output, &format!("After:  {}  {}", after.time, after.server))?;
    let lines = comparison_lines(&before.metrics, &after.metrics);
    if lines.is_empty() {
        return print_line(output, "The two results have no measurement in common");
    }
    lines.iter().try_for_each(|line| print_line(output, line))
}

/// A number from the history, or else the path of a file.
fn find(name: &str) -> Result<PathBuf> {
    let Ok(number) = name.parse::<usize>() else {
        return Ok(name.into());
    };
    let paths = storage::list()?;
    let path = number.checked_sub(1).and_then(|position| paths.get(position));
    path.cloned().ok_or_else(|| Error::NoSuchResult(format!("there is no saved result number {number}")))
}

fn read_run(path: &Path) -> Result<SavedRun> {
    let text = storage::read(path)?;
    parse_run(&text).ok_or_else(|| Error::NoSuchResult(format!("{} is no saved result", path.display())))
}

fn parse_run(text: &str) -> Option<SavedRun> {
    let document: Value = serde_json::from_str(text).ok()?;
    let tests = document["tests"].as_array()?;
    Some(SavedRun {
        time: printable(document["time"].as_str()?),
        server: printable(tests.first()?["server"].as_str()?),
        metrics: tests.iter().flat_map(test_metrics).collect(),
    })
}

fn printable(text: &str) -> String {
    text.chars().filter(|character| !character.is_control()).take(LONGEST_TEXT).collect()
}

fn test_metrics(test: &Value) -> Vec<Metric> {
    let protocol = if test["protocol"] == "udp" { "UDP" } else { "TCP" };
    let way = match test["direction"].as_str() {
        Some("upload") => "upload",
        Some("download") => "download",
        _ => "both ways",
    };
    let mut metrics = Vec::new();
    let mut add = |name: String, value: &Value, unit| {
        metrics.extend(value.as_f64().map(|value| Metric { name, value, unit }));
    };
    for direction in ["upload", "download"] {
        let label = if way == direction { way.to_owned() } else { format!("{direction} ({way})") };
        let result = &test[direction];
        add(format!("{protocol} {label}"), &result["bits_per_second"], Unit::BitsPerSecond);
        add(format!("{protocol} {label} loss"), &result["lost_percent"], Unit::Percent);
    }
    let latency = &test["latency"];
    add(format!("Latency idle, {protocol} {way}"), &latency["idle"]["average_ms"], Unit::Millis);
    add(format!("Latency loaded, {protocol} {way}"), &latency["loaded"]["average_ms"], Unit::Millis);
    metrics
}

/// Only what both runs measured can be compared.
fn comparison_lines(before: &[Metric], after: &[Metric]) -> Vec<String> {
    let pairs = before.iter().filter_map(|old| {
        let new = after.iter().find(|new| (&new.name, new.unit) == (&old.name, old.unit))?;
        Some((old, new))
    });
    pairs
        .map(|(old, new)| {
            format!("  {:<32} {:>13} -> {:>13}  {}", old.name, old.shown(), new.shown(), change(old, new))
        })
        .collect()
}

fn change(old: &Metric, new: &Metric) -> String {
    if old.unit == Unit::Percent {
        return format!("{:+.2} points", new.value - old.value);
    }
    if old.value == 0.0 {
        return "from zero".to_owned();
    }
    format!("{:+.1}%", (new.value - old.value) / old.value * 100.0)
}

impl Metric {
    fn shown(&self) -> String {
        match self.unit {
            Unit::BitsPerSecond => format::rate(self.value),
            Unit::Millis => format!("{:.2} ms", self.value),
            Unit::Percent => format!("{:.2}%", self.value),
        }
    }
}

impl SavedRun {
    fn speeds(&self) -> String {
        let speeds = self.metrics.iter().filter(|metric| metric.unit == Unit::BitsPerSecond);
        speeds.map(|metric| format!("{} {}", metric.name, metric.shown())).collect::<Vec<_>>().join(", ")
    }
}
