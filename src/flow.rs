//! State of the traffic in one direction, shared by the threads that move the data and the
//! loop that watches them.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use crate::settings::{Direction, TestSettings};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Client,
    Server,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    Sender,
    Receiver,
}

impl Side {
    pub fn role_in(self, direction: Direction) -> Role {
        match (self, direction) {
            (Self::Client, Direction::Upload) | (Self::Server, Direction::Download) => Role::Sender,
            (Self::Client, Direction::Download) | (Self::Server, Direction::Upload) => Role::Receiver,
        }
    }
}

pub struct Flow {
    pub direction: Direction,
    pub role: Role,
    pub omit: Duration,
    /// How long the flow may take. One that moves a fixed amount usually ends earlier.
    pub total: Duration,
    /// One entry per UDP stream. Set by the sender when it is done, or by the peer's message
    /// on the receiving side.
    pub packet_counts: Vec<OnceLock<u64>>,
    start: OnceLock<Instant>,
    early_end: OnceLock<Instant>,
    active_streams: AtomicUsize,
    bytes: AtomicU64,
    is_cancelled: AtomicBool,
}

impl Flow {
    pub fn new(direction: Direction, side: Side, settings: &TestSettings) -> Self {
        let streams = usize::from(settings.parallel);
        Self {
            direction,
            role: side.role_in(direction),
            omit: settings.omit(),
            total: settings.total(),
            packet_counts: (0..streams).map(|_| OnceLock::new()).collect(),
            start: OnceLock::new(),
            early_end: OnceLock::new(),
            active_streams: AtomicUsize::new(streams),
            bytes: AtomicU64::new(0),
            is_cancelled: AtomicBool::new(false),
        }
    }

    /// Starts the clock unless another stream of this flow already did.
    pub fn start(&self) -> Instant {
        *self.start.get_or_init(Instant::now)
    }

    pub fn started_at(&self) -> Option<Instant> {
        self.start.get().copied()
    }

    /// Every stream calls this once when it has moved its part of a fixed amount.
    pub fn finish_stream(&self) {
        if self.active_streams.fetch_sub(1, Ordering::Relaxed) == 1 {
            self.early_end.get_or_init(Instant::now);
        }
    }

    pub fn has_ended_early(&self) -> bool {
        self.early_end.get().is_some()
    }

    /// The time the flow took, or may take while it still runs.
    pub fn length(&self) -> Duration {
        match (self.started_at(), self.early_end.get()) {
            (Some(start), Some(end)) => end.saturating_duration_since(start).min(self.total),
            _ => self.total,
        }
    }

    pub fn add_bytes(&self, count: usize) {
        self.bytes.fetch_add(count as u64, Ordering::Relaxed);
    }

    /// Everything that moved so far, with the omitted seconds.
    pub fn bytes(&self) -> u64 {
        self.bytes.load(Ordering::Relaxed)
    }

    /// Asks the threads of this flow to end soon.
    pub fn cancel(&self) {
        self.is_cancelled.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.is_cancelled.load(Ordering::Relaxed)
    }
}
