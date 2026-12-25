//! Turns measurements into a grade and into what the line is good for.
//!
//! Only TCP tests without a rate or buffer limit count, because only they fill the line.

use std::fmt;
use std::time::Duration;

use crate::report::TestReport;
use crate::session::results::total_tcp;
use crate::settings::{Direction, Transport};

#[cfg(test)]
mod tests;

/// Fewer answers under load than this say little about the latency.
const LEAST_SAMPLES: usize = 5;
const MEGABIT: f64 = 1e6;

/// Upper bounds of the added latency in milliseconds for each grade but the last.
const GRADE_LIMITS_MS: [(u64, Grade); 5] =
    [(5, Grade::APlus), (30, Grade::A), (60, Grade::B), (200, Grade::C), (400, Grade::D)];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grade {
    APlus,
    A,
    B,
    C,
    D,
    F,
}

/// What the line needs for one kind of use. A missing entry does not matter for it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Need {
    pub name: &'static str,
    pub key: &'static str,
    download_mbps: Option<f64>,
    upload_mbps: Option<f64>,
    latency_ms: Option<f64>,
    variation_ms: Option<f64>,
}

const NEEDS: [Need; 3] = [
    Need {
        name: "Video calls",
        key: "video_calls",
        download_mbps: Some(4.0),
        upload_mbps: Some(4.0),
        latency_ms: Some(150.0),
        variation_ms: Some(30.0),
    },
    Need {
        name: "Online games",
        key: "online_games",
        download_mbps: Some(3.0),
        upload_mbps: Some(1.0),
        latency_ms: Some(80.0),
        variation_ms: Some(15.0),
    },
    Need {
        name: "4K streaming",
        key: "streaming_4k",
        download_mbps: Some(25.0),
        upload_mbps: None,
        latency_ms: None,
        variation_ms: None,
    },
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Suitable,
    /// What falls short.
    Unsuitable(&'static str),
    /// What was not measured.
    Unknown(&'static str),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Assessment {
    /// Empty when there were too few answers under load.
    pub added_latency: Option<Duration>,
    pub verdicts: Vec<(Need, Verdict)>,
}

/// The worst values of all tests that filled the line.
#[derive(Debug, Default)]
struct Measured {
    download_mbps: Option<f64>,
    upload_mbps: Option<f64>,
    added_latency: Option<Duration>,
    latency_ms: Option<f64>,
    variation_ms: Option<f64>,
}

impl Assessment {
    /// Returns `None` when no test filled the line.
    pub fn of(reports: &[TestReport]) -> Option<Self> {
        let full_load: Vec<&TestReport> = reports.iter().filter(|report| fills_the_line(report)).collect();
        if full_load.is_empty() {
            return None;
        }
        let measured = Measured::collect(&full_load);
        let verdicts = NEEDS.map(|need| (need, need.judge(&measured))).to_vec();
        Some(Self { added_latency: measured.added_latency, verdicts })
    }

    pub fn grade(&self) -> Option<Grade> {
        self.added_latency.map(Grade::for_added_latency)
    }
}

fn fills_the_line(report: &TestReport) -> bool {
    matches!(report.settings.transport, Transport::Tcp(tcp) if tcp.rate_bps.is_none() && tcp.buffer_bytes.is_none())
}

impl Measured {
    fn collect(reports: &[&TestReport]) -> Self {
        let mut measured = Self::default();
        for report in reports {
            measured.note_speeds(report);
            measured.note_latency(report);
        }
        measured
    }

    fn note_speeds(&mut self, report: &TestReport) {
        for &direction in report.settings.traffic.directions() {
            let total = total_tcp(&report.results.tcp_streams(direction));
            let speed = crate::format::bits_per_second(total.timed, total.elapsed) / MEGABIT;
            let slowest = match direction {
                Direction::Upload => &mut self.upload_mbps,
                Direction::Download => &mut self.download_mbps,
            };
            *slowest = Some(slowest.map_or(speed, |known| known.min(speed)));
        }
    }

    fn note_latency(&mut self, report: &TestReport) {
        let loaded = report.loaded_latency.filter(|loaded| loaded.samples >= LEAST_SAMPLES);
        let (Some(idle), Some(loaded)) = (report.idle_latency, loaded) else { return };
        let millis = |duration: Duration| duration.as_secs_f64() * 1000.0;
        let largest = |known: Option<f64>, new: f64| Some(known.map_or(new, |known| known.max(new)));
        self.added_latency = self.added_latency.max(Some(loaded.average.saturating_sub(idle.average)));
        self.latency_ms = largest(self.latency_ms, millis(loaded.average));
        self.variation_ms = largest(self.variation_ms, millis(loaded.variation));
    }
}

impl Need {
    fn judge(&self, measured: &Measured) -> Verdict {
        let checks = [
            ("download speed", self.download_mbps, measured.download_mbps, Better::Higher),
            ("upload speed", self.upload_mbps, measured.upload_mbps, Better::Higher),
            ("latency under load", self.latency_ms, measured.latency_ms, Better::Lower),
            ("latency variation", self.variation_ms, measured.variation_ms, Better::Lower),
        ];
        let mut missing = None;
        for (name, limit, value, better) in checks {
            match (limit, value) {
                (Some(limit), Some(value)) if !better.is_met(value, limit) => {
                    return Verdict::Unsuitable(name);
                }
                (Some(_), None) => missing = missing.or(Some(name)),
                _ => {}
            }
        }
        missing.map_or(Verdict::Suitable, Verdict::Unknown)
    }
}

#[derive(Clone, Copy)]
enum Better {
    Higher,
    Lower,
}

impl Better {
    fn is_met(self, value: f64, limit: f64) -> bool {
        match self {
            Self::Higher => value >= limit,
            Self::Lower => value <= limit,
        }
    }
}

impl Grade {
    fn for_added_latency(added: Duration) -> Self {
        let mut limits = GRADE_LIMITS_MS.iter();
        let fitting = limits.find(|(limit_ms, _)| added < Duration::from_millis(*limit_ms));
        fitting.map_or(Self::F, |(_, grade)| *grade)
    }
}

impl fmt::Display for Grade {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::APlus => "A+",
            Self::A => "A",
            Self::B => "B",
            Self::C => "C",
            Self::D => "D",
            Self::F => "F",
        })
    }
}

impl fmt::Display for Verdict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Suitable => f.write_str("suitable"),
            Self::Unsuitable(reason) => write!(f, "not suitable ({reason})"),
            Self::Unknown(missing) => write!(f, "unknown ({missing} not measured)"),
        }
    }
}
