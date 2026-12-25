//! What a running test shows, and flows split into intervals.

use std::time::{Duration, Instant};

use crate::flow::Flow;
use crate::settings::Direction;

#[cfg(test)]
mod tests;

/// The intervals that are reported.
pub const REPORT_STEP: Duration = Duration::from_secs(1);
/// Finer ones for the live screen.
pub const SAMPLE_STEP: Duration = Duration::from_millis(250);
/// A leftover shorter than this gives a meaningless rate, so it gets no interval of its own.
const SHORTEST_FINAL_INTERVAL: Duration = Duration::from_millis(200);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Interval {
    pub direction: Direction,
    pub from: Duration,
    pub to: Duration,
    pub bytes: u64,
    pub is_omitted: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Progress {
    Interval(Interval),
    Sample(Interval),
    /// A ping was answered under load.
    RoundTrip(Duration),
}

/// Follows one flow. Once its time has passed the last interval is returned and the rest is
/// ignored, so a receiver may linger for late packets without causing empty intervals.
pub struct IntervalTracker {
    step: Duration,
    from: Duration,
    bytes_before: u64,
    is_finished: bool,
}

impl IntervalTracker {
    pub fn new(step: Duration) -> Self {
        Self { step, from: Duration::ZERO, bytes_before: 0, is_finished: false }
    }

    pub fn poll(&mut self, flow: &Flow, now: Instant) -> Option<Interval> {
        let elapsed = now.saturating_duration_since(flow.started_at()?);
        let end = flow.length();
        // A flow that ended early may have done so just before the previous poll.
        let to = elapsed.min(end).max(self.from);
        if self.is_finished || !self.is_due(to, end) {
            return None;
        }
        self.is_finished = to >= end;
        let length = to - self.from;
        if self.is_finished && length < SHORTEST_FINAL_INTERVAL.min(self.step) {
            return None;
        }
        let bytes_now = flow.bytes();
        let interval = Interval {
            direction: flow.direction,
            from: self.from,
            to,
            bytes: bytes_now - self.bytes_before,
            is_omitted: self.from + length / 2 < flow.omit,
        };
        self.from = to;
        self.bytes_before = bytes_now;
        Some(interval)
    }

    /// Intervals end on whole steps of the test, so small delays do not add up.
    fn is_due(&self, to: Duration, end: Duration) -> bool {
        let steps = |time: Duration| time.as_nanos() / self.step.as_nanos();
        to >= end || steps(to) > steps(self.from)
    }
}
