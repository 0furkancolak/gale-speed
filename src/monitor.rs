//! Repeats a short measurement and appends each one to a CSV file.

use std::fs::{File, OpenOptions};
use std::io::{self, BufRead, BufReader, Write};
use std::path::Path;
use std::thread;
use std::time::{Duration, Instant, SystemTime};

use crate::cli::MonitorOptions;
use crate::client;
use crate::display::{Silence, print_line};
use crate::error::Result;
use crate::format;
use crate::report::{TestReport, millis};
use crate::session::results::{total_tcp, total_udp};
use crate::settings::{Direction, Transport};
use crate::storage::file_error;
use crate::timestamp::utc;

#[cfg(test)]
mod tests;

const HEADER: &str = "time,upload_bits_per_second,download_bits_per_second,upload_lost_percent,\
                      download_lost_percent,idle_latency_ms,loaded_latency_ms,error";

/// One line of the file. Whatever was not measured stays empty.
#[derive(Debug, Default, PartialEq)]
struct Row {
    upload_bps: Option<f64>,
    download_bps: Option<f64>,
    upload_lost_percent: Option<f64>,
    download_lost_percent: Option<f64>,
    idle_ms: Option<f64>,
    loaded_ms: Option<f64>,
    error: Option<String>,
}

/// A failed round becomes a line of its own and does not end the monitoring.
pub fn run(options: &MonitorOptions, output: &mut dyn Write) -> Result<()> {
    client::load_key(&options.target)?;
    let mut file = open(&options.csv).map_err(|error| file_error(&options.csv, error))?;
    let start = Instant::now();
    let mut round: u32 = 0;
    while options.count.is_none_or(|count| round < count) {
        wait_until(start + options.every.saturating_mul(round));
        let time = utc(SystemTime::now());
        let row = measure(options);
        // One write per line, so that a reader never sees half of one.
        let line = format!("{time},{}\n", row.to_csv());
        file.write_all(line.as_bytes()).map_err(|error| file_error(&options.csv, error))?;
        print_line(output, &format!("{time}  {}", row.describe()))?;
        round = round.saturating_add(1);
    }
    Ok(())
}

fn measure(options: &MonitorOptions) -> Row {
    match client::run_tests(&options.target, &options.plan, &mut Silence) {
        Ok(reports) => Row::of(&reports),
        Err(error) => Row { error: Some(error.to_string()), ..Row::default() },
    }
}

fn wait_until(moment: Instant) {
    thread::sleep(moment.saturating_duration_since(Instant::now()));
}

/// Continues a file of an earlier run, but never one with other columns.
fn open(path: &Path) -> io::Result<File> {
    let mut file = OpenOptions::new().read(true).append(true).create(true).open(path)?;
    let mut first_line = String::new();
    // A foreign file may have no line breaks at all.
    let longest = HEADER.len() as u64 + 2;
    BufReader::new(io::Read::take(&file, longest)).read_line(&mut first_line)?;
    match first_line.trim_end() {
        "" => writeln!(file, "{HEADER}")?,
        HEADER => {}
        _ => return Err(io::Error::new(io::ErrorKind::InvalidData, "the file has other columns")),
    }
    Ok(file)
}

impl Row {
    fn of(reports: &[TestReport]) -> Self {
        let mut row = Self::default();
        for report in reports {
            for &direction in report.settings.traffic.directions() {
                row.note_direction(report, direction);
            }
            let worst = |known: Option<f64>, new: Option<Duration>| {
                new.map(millis).into_iter().chain(known).reduce(f64::max)
            };
            row.idle_ms = worst(row.idle_ms, report.idle_latency.map(|latency| latency.average));
            row.loaded_ms = worst(row.loaded_ms, report.loaded_latency.map(|latency| latency.average));
        }
        row
    }

    fn note_direction(&mut self, report: &TestReport, direction: Direction) {
        let (speed, lost_percent) = match report.settings.transport {
            Transport::Tcp(_) => {
                let total = total_tcp(&report.results.tcp_streams(direction));
                (format::bits_per_second(total.timed, total.elapsed), None)
            }
            Transport::Udp(_) => {
                let total = total_udp(&report.results.udp_streams(direction));
                let speed = format::bits_per_second(total.received_bytes, report.settings.duration());
                (speed, Some(format::percentage(total.lost, total.sent())))
            }
        };
        match direction {
            Direction::Upload => (self.upload_bps, self.upload_lost_percent) = (Some(speed), lost_percent),
            Direction::Download => {
                (self.download_bps, self.download_lost_percent) = (Some(speed), lost_percent);
            }
        }
    }

    fn to_csv(&self) -> String {
        let whole = |value: Option<f64>| value.map_or(String::new(), |value| format!("{value:.0}"));
        let fine = |value: Option<f64>| value.map_or(String::new(), |value| format!("{value:.3}"));
        [
            whole(self.upload_bps),
            whole(self.download_bps),
            fine(self.upload_lost_percent),
            fine(self.download_lost_percent),
            fine(self.idle_ms),
            fine(self.loaded_ms),
            self.error.as_deref().map_or(String::new(), quote),
        ]
        .join(",")
    }

    fn describe(&self) -> String {
        if let Some(error) = &self.error {
            return format!("failed: {error}");
        }
        let parts = [
            self.upload_bps.map(|speed| format!("upload {}", format::rate(speed))),
            self.upload_lost_percent.map(|lost| format!("upload loss {lost:.2}%")),
            self.download_bps.map(|speed| format!("download {}", format::rate(speed))),
            self.download_lost_percent.map(|lost| format!("download loss {lost:.2}%")),
            self.idle_ms.map(|time| format!("idle {time:.2} ms")),
            self.loaded_ms.map(|time| format!("under load {time:.2} ms")),
        ];
        parts.into_iter().flatten().collect::<Vec<_>>().join(", ")
    }
}

/// Quoted text may hold commas, and a quote in it is doubled. Line breaks become spaces.
fn quote(text: &str) -> String {
    format!("\"{}\"", text.replace(['\r', '\n'], " ").replace('"', "\"\""))
}
