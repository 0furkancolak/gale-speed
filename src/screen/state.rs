//! What the live screen knows about the running tests.

use std::net::SocketAddr;
use std::time::Duration;

use crate::format;
use crate::progress::{Interval, Progress};
use crate::settings::{Direction, TestSettings};

#[cfg(test)]
mod tests;

/// Weight of the newest sample in the shown speed, so that the large number stays readable.
const SMOOTHING: f64 = 0.5;

/// Messages from the thread that runs the tests.
#[derive(Debug, Clone)]
pub enum Update {
    Queued(u64),
    Started { settings: TestSettings, server: SocketAddr },
    Progress(Progress),
    Finished,
}

#[derive(Debug, Default)]
pub struct Lane {
    pub speed_bps: Option<f64>,
    /// Seconds and bits per second.
    pub history: Vec<(f64, f64)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Phase {
    #[default]
    Connecting,
    Queued(u64),
    Running,
    Finished,
}

#[derive(Debug, Default)]
pub struct State {
    pub phase: Phase,
    pub test: Option<(TestSettings, SocketAddr)>,
    pub upload: Lane,
    pub download: Lane,
    pub elapsed: Duration,
    /// Microseconds of every answered ping of the running test.
    pub round_trips: Vec<u64>,
    pub last_round_trip: Option<Duration>,
}

impl State {
    pub fn apply(&mut self, update: Update) {
        match update {
            Update::Queued(position) => self.phase = Phase::Queued(position),
            Update::Started { settings, server } => self.start(settings, server),
            Update::Progress(Progress::Sample(sample)) => self.add_sample(&sample),
            Update::Progress(Progress::RoundTrip(time)) => {
                self.round_trips.push(micros(time));
                self.last_round_trip = Some(time);
            }
            Update::Progress(Progress::Interval(_)) => {}
            Update::Finished => self.phase = Phase::Finished,
        }
    }

    /// The other direction keeps its values when each has a test of its own.
    fn start(&mut self, settings: TestSettings, server: SocketAddr) {
        for &direction in settings.traffic.directions() {
            *self.lane_mut(direction) = Lane::default();
        }
        self.phase = Phase::Running;
        self.test = Some((settings, server));
        self.elapsed = Duration::ZERO;
        self.round_trips.clear();
        self.last_round_trip = None;
    }

    fn add_sample(&mut self, sample: &Interval) {
        let speed = format::bits_per_second(sample.bytes, sample.to - sample.from);
        self.elapsed = self.elapsed.max(sample.to);
        let lane = self.lane_mut(sample.direction);
        let shown = lane.speed_bps.map_or(speed, |known| known + (speed - known) * SMOOTHING);
        lane.speed_bps = Some(shown);
        lane.history.push((sample.to.as_secs_f64(), speed));
    }

    pub fn lane(&self, direction: Direction) -> &Lane {
        match direction {
            Direction::Upload => &self.upload,
            Direction::Download => &self.download,
        }
    }

    fn lane_mut(&mut self, direction: Direction) -> &mut Lane {
        match direction {
            Direction::Upload => &mut self.upload,
            Direction::Download => &mut self.download,
        }
    }
}

fn micros(duration: Duration) -> u64 {
    u64::try_from(duration.as_micros()).unwrap_or(u64::MAX)
}
