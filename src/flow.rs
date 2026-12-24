//! State of the traffic in one direction, shared by the threads that move the data and the
//! loop that watches them.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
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
    pub total: Duration,
    /// Set by a UDP sender when it is done, or by the peer's message on the receiving side.
    pub packet_count: OnceLock<u64>,
    start: OnceLock<Instant>,
    bytes: AtomicU64,
    is_cancelled: AtomicBool,
}

impl Flow {
    pub fn new(direction: Direction, side: Side, settings: &TestSettings) -> Self {
        Self {
            direction,
            role: side.role_in(direction),
            omit: settings.omit(),
            total: settings.total(),
            packet_count: OnceLock::new(),
            start: OnceLock::new(),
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
