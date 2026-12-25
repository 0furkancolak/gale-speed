//! Round trip times over the control connection, before and during the load.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use crate::connection::{Control, sleep_towards};
use crate::error::{Error, Result};
use crate::protocol::Message;

#[cfg(test)]
mod tests;

const IDLE_SAMPLES: usize = 20;
/// A slow line gets fewer idle samples instead of a long wait.
const IDLE_LIMIT: Duration = Duration::from_secs(2);
const LOADED_INTERVAL: Duration = Duration::from_millis(100);
/// Shorter than the time a server grants beyond the agreed one.
const PONG_LIMIT: Duration = Duration::from_secs(4);
const PERCENTILE: usize = 95;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LatencySummary {
    pub samples: usize,
    pub min: Duration,
    pub average: Duration,
    pub p95: Duration,
    /// Average difference between one round trip and the next.
    pub variation: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Idle,
    /// Traffic flows, but the omitted seconds are not over.
    Omitted,
    Loaded,
}

#[derive(Default)]
pub struct Pinger {
    next_id: u64,
    unanswered: VecDeque<Ping>,
    last_ping_at: Option<Instant>,
    idle: Vec<Duration>,
    loaded: Vec<Duration>,
}

struct Ping {
    id: u64,
    phase: Phase,
    sent_at: Instant,
}

impl Pinger {
    /// Sends one ping after the other while nothing else uses the line. A server that does
    /// not answer is not an error here; the next step will notice it.
    pub fn measure_idle(&mut self, control: &mut Control) -> Result<()> {
        let deadline = Instant::now() + IDLE_LIMIT;
        while self.idle.len() < IDLE_SAMPLES && Instant::now() < deadline {
            if self.unanswered.is_empty() {
                self.ping(control, Phase::Idle)?;
            }
            match control.poll()? {
                Some(Message::Pong(id)) => {
                    self.record_pong(id, Instant::now())?;
                }
                Some(_) => return Err(Error::InvalidMessage("expected a pong")),
                None => {}
            }
        }
        Ok(())
    }

    /// Sends `count` pings at a steady pace and tells the number and the time of each one.
    /// A ping never overtakes another, so a slow answer delays the next one.
    pub fn measure_steadily(
        &mut self,
        control: &mut Control,
        count: u16,
        interval: Duration,
        on_round_trip: &mut dyn FnMut(u16, Duration) -> Result<()>,
    ) -> Result<()> {
        let start = Instant::now();
        for number in 0..count {
            let due = start + interval * u32::from(number);
            while Instant::now() < due {
                sleep_towards(due);
            }
            self.ping(control, Phase::Idle)?;
            on_round_trip(number + 1, self.await_pong(control)?)?;
        }
        Ok(())
    }

    fn await_pong(&mut self, control: &mut Control) -> Result<Duration> {
        let deadline = Instant::now() + PONG_LIMIT;
        while Instant::now() < deadline {
            match control.poll()? {
                Some(Message::Pong(id)) => return self.record_pong(id, Instant::now()),
                Some(_) => return Err(Error::InvalidMessage("expected a pong")),
                None => {}
            }
        }
        Err(Error::Timeout("waiting for the answer to a ping"))
    }

    /// Under load pings leave on schedule, whether or not earlier ones were answered.
    pub fn ping_if_due(&mut self, control: &Control, phase: Phase) -> Result<()> {
        if self.last_ping_at.is_some_and(|last| last.elapsed() < LOADED_INTERVAL) {
            return Ok(());
        }
        self.ping(control, phase)
    }

    fn ping(&mut self, control: &Control, phase: Phase) -> Result<()> {
        let sent_at = Instant::now();
        self.last_ping_at = Some(sent_at);
        self.unanswered.push_back(Ping { id: self.next_id, phase, sent_at });
        control.send(&Message::Ping(self.next_id))?;
        self.next_id += 1;
        Ok(())
    }

    /// Returns the round trip time.
    pub fn record_pong(&mut self, id: u64, now: Instant) -> Result<Duration> {
        let ping = self
            .unanswered
            .pop_front()
            .filter(|ping| ping.id == id)
            .ok_or(Error::InvalidMessage("a pong without its ping"))?;
        let round_trip = now.duration_since(ping.sent_at);
        match ping.phase {
            Phase::Idle => self.idle.push(round_trip),
            Phase::Omitted => {}
            Phase::Loaded => self.loaded.push(round_trip),
        }
        Ok(round_trip)
    }

    pub fn idle(&self) -> Option<LatencySummary> {
        summarize(&self.idle)
    }

    pub fn loaded(&self) -> Option<LatencySummary> {
        summarize(&self.loaded)
    }
}

fn summarize(round_trips: &[Duration]) -> Option<LatencySummary> {
    let mut sorted = round_trips.to_vec();
    sorted.sort_unstable();
    let differences: Vec<Duration> = round_trips.windows(2).map(|pair| pair[1].abs_diff(pair[0])).collect();
    Some(LatencySummary {
        samples: sorted.len(),
        min: *sorted.first()?,
        average: average(&sorted),
        p95: sorted[nearest_rank(sorted.len())],
        variation: average(&differences),
    })
}

fn nearest_rank(count: usize) -> usize {
    (count * PERCENTILE).div_ceil(100).saturating_sub(1)
}

fn average(durations: &[Duration]) -> Duration {
    let count = u32::try_from(durations.len()).unwrap_or(u32::MAX);
    durations.iter().sum::<Duration>().checked_div(count).unwrap_or_default()
}
