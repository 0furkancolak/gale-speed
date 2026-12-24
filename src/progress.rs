//! Interval lines printed while a test runs.

use std::io::Write;
use std::time::{Duration, Instant};

use crate::error::{Error, Result};
use crate::format;

#[cfg(test)]
mod tests;

const INTERVAL: Duration = Duration::from_secs(1);
/// A leftover shorter than this gives a meaningless rate, so it gets no line of its own.
const SHORTEST_FINAL_INTERVAL: Duration = Duration::from_millis(200);

/// Once the test duration has passed the last line is printed and the rest is ignored, so a
/// receiver may linger for late packets without printing empty intervals.
pub struct Progress<'a> {
    output: &'a mut dyn Write,
    duration: Duration,
    is_finished: bool,
    test_start: Instant,
    interval_start: Instant,
    interval_bytes: u64,
}

impl<'a> Progress<'a> {
    pub fn new(output: &'a mut dyn Write, duration: Duration) -> Self {
        let now = Instant::now();
        Self { output, duration, is_finished: false, test_start: now, interval_start: now, interval_bytes: 0 }
    }

    /// Moves the clock to the moment data starts to flow.
    pub fn restart(&mut self, now: Instant) {
        self.test_start = now;
        self.is_finished = false;
        self.interval_start = now;
        self.interval_bytes = 0;
    }

    pub fn add_bytes(&mut self, count: usize) {
        self.interval_bytes += count as u64;
    }

    pub fn print_if_due(&mut self, now: Instant) -> Result<()> {
        if self.is_finished {
            return Ok(());
        }
        let test_end = self.test_start + self.duration;
        self.is_finished = now >= test_end;
        let now = now.min(test_end);
        let shortest = if self.is_finished { SHORTEST_FINAL_INTERVAL } else { INTERVAL };
        if now.duration_since(self.interval_start) < shortest {
            return Ok(());
        }
        self.print_interval(now)
    }

    fn print_interval(&mut self, now: Instant) -> Result<()> {
        let from = self.interval_start.duration_since(self.test_start);
        let to = now.duration_since(self.test_start);
        let speed = format::bits_per_second(self.interval_bytes, to - from);
        writeln!(
            self.output,
            "  {:6.1} - {:5.1} s  {:>11}  {:>13}",
            from.as_secs_f64(),
            to.as_secs_f64(),
            format::size(self.interval_bytes),
            format::rate(speed),
        )
        .map_err(Error::Output)?;
        self.interval_start = now;
        self.interval_bytes = 0;
        Ok(())
    }
}
