use std::time::{Duration, Instant};

use crate::error::{Error, Result};
use crate::flow::{Flow, Role, Side};
use crate::settings::{Direction, TestSettings, Transport};

#[cfg(test)]
mod tests;

const IDLE_LIMIT: Duration = Duration::from_secs(5);
/// Less than this per idle limit counts as nothing, so a peer cannot hold the server by
/// dripping single bytes.
const LEAST_PROGRESS_BYTES: u64 = 1024;
/// Slow UDP tests are only stuck once several packets in a row are missing.
const MISSING_PACKETS: f64 = 3.0;

/// Ends a test in which nothing moves any more although both sides are still connected.
pub struct Watchdog {
    limit: Duration,
    /// One entry per flow, in the same order.
    progress: Vec<Progress>,
    /// Only set where the control connection is the sole sign of life: a UDP sender cannot
    /// see whether its peer still listens, but a healthy client keeps pinging.
    last_message_at: Option<Instant>,
    start: Instant,
}

struct Progress {
    bytes: u64,
    at: Instant,
    is_visible: bool,
}

impl Watchdog {
    pub fn new(settings: &TestSettings, side: Side, flows: &[Flow], start: Instant) -> Self {
        let is_udp = matches!(settings.transport, Transport::Udp(_));
        let is_visible = |flow: &Flow| !is_udp || flow.role == Role::Receiver;
        let has_client_data = settings.traffic.includes(Direction::Upload);
        let needs_messages = is_udp && side == Side::Server && !has_client_data;
        Self {
            limit: idle_limit(settings.transport),
            progress: flows
                .iter()
                .map(|flow| Progress { bytes: 0, at: start, is_visible: is_visible(flow) })
                .collect(),
            last_message_at: needs_messages.then_some(start),
            start,
        }
    }

    pub fn note_message(&mut self, now: Instant) {
        if let Some(last_message_at) = &mut self.last_message_at {
            *last_message_at = now;
        }
    }

    pub fn check(&mut self, flows: &[Flow], now: Instant) -> Result<()> {
        for (progress, flow) in self.progress.iter_mut().zip(flows) {
            let end = flow.started_at().unwrap_or(self.start) + flow.total;
            if now >= end {
                continue;
            }
            progress.update(flow.bytes(), now);
            let is_silent = self.last_message_at.is_some_and(|last| now.duration_since(last) > self.limit);
            if is_silent || progress.is_stuck(now, self.limit) {
                return Err(Error::Stalled);
            }
        }
        Ok(())
    }
}

impl Progress {
    fn update(&mut self, bytes: u64, now: Instant) {
        if bytes - self.bytes >= LEAST_PROGRESS_BYTES {
            self.bytes = bytes;
            self.at = now;
        }
    }

    fn is_stuck(&self, now: Instant, limit: Duration) -> bool {
        self.is_visible && now.duration_since(self.at) > limit
    }
}

fn idle_limit(transport: Transport) -> Duration {
    match transport {
        Transport::Tcp(_) => IDLE_LIMIT,
        Transport::Udp(udp) => {
            let packet_secs = f64::from(udp.payload_bytes) * 8.0 / udp.rate_bps as f64;
            IDLE_LIMIT + Duration::from_secs_f64(packet_secs * MISSING_PACKETS)
        }
    }
}
