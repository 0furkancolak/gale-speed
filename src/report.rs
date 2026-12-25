//! Turns finished tests into text or JSON.

use std::net::SocketAddr;
use std::time::Duration;

use crate::latency::LatencySummary;
use crate::progress::Interval;
use crate::session::results::Results;
use crate::settings::{Direction, TestSettings};

mod assessment;
mod json;
mod text;

pub use assessment::assessment_lines;
pub use json::{failure, success};
pub use text::{heading, interval_line, latency_line, queue_line, summary};

pub struct TestReport {
    pub settings: TestSettings,
    pub server: SocketAddr,
    pub intervals: Vec<Interval>,
    pub idle_latency: Option<LatencySummary>,
    pub loaded_latency: Option<LatencySummary>,
    pub results: Results,
}

pub fn millis(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1000.0
}

pub fn title(direction: Direction) -> &'static str {
    match direction {
        Direction::Upload => "Upload",
        Direction::Download => "Download",
    }
}
