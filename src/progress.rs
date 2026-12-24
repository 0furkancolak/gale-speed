//! Splits a running flow into intervals of one second.

use std::time::{Duration, Instant};

use crate::flow::Flow;
use crate::settings::Direction;

#[cfg(test)]
mod tests;

const INTERVAL_SECS: u64 = 1;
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

/// Follows one flow. Once its time has passed the last interval is returned and the rest is
/// ignored, so a receiver may linger for late packets without causing empty intervals.
#[derive(Default)]
pub struct IntervalTracker {
    from: Duration,
    bytes_before: u64,
    is_finished: bool,
}

impl IntervalTracker {
    pub fn poll(&mut self, flow: &Flow, now: Instant) -> Option<Interval> {
        let elapsed = now.saturating_duration_since(flow.started_at()?);
        let to = elapsed.min(flow.total);
        if self.is_finished || !self.is_due(to, flow.total) {
            return None;
        }
        self.is_finished = to == flow.total;
        let length = to - self.from;
        if self.is_finished && length < SHORTEST_FINAL_INTERVAL {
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

    /// Intervals end on whole seconds of the test, so small delays do not add up.
    fn is_due(&self, to: Duration, total: Duration) -> bool {
        to == total || to.as_secs() >= self.from.as_secs() + INTERVAL_SECS
    }
}
