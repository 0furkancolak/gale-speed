use std::time::Duration;

use crate::settings::{TcpSettings, share};

#[cfg(test)]
mod tests;

/// A paced stream sends chunks of about this length in time.
const CHUNKS_PER_SECOND: u64 = 50;
const SHORTEST_CHUNK: usize = 100;

/// One stream's part of the rate and the amount of its direction.
#[derive(Debug, Clone, Copy, Default)]
pub struct StreamLimits {
    rate_bps: Option<u64>,
    amount_bytes: Option<u64>,
}

impl StreamLimits {
    pub fn new(settings: TcpSettings, parallel: u8, index: u8) -> Self {
        let part = |total: u64| share(total, parallel, index);
        Self { rate_bps: settings.rate_bps.map(part), amount_bytes: settings.amount_bytes.map(part) }
    }

    pub fn has_amount(&self) -> bool {
        self.amount_bytes.is_some()
    }

    pub fn is_complete(&self, moved: u64) -> bool {
        self.amount_bytes.is_some_and(|amount| moved >= amount)
    }

    /// Small enough that a low rate flows evenly instead of in bursts.
    pub fn chunk_length(&self, longest: usize) -> usize {
        let paced = self.rate_bps.map(|rate| rate / 8 / CHUNKS_PER_SECOND);
        paced
            .and_then(|length| usize::try_from(length).ok())
            .map_or(longest, |length| length.clamp(SHORTEST_CHUNK, longest))
    }

    /// Never goes beyond the amount.
    pub fn next_length(&self, sent: u64, chunk_length: usize) -> usize {
        let remaining = self.amount_bytes.map_or(u64::MAX, |amount| amount.saturating_sub(sent));
        usize::try_from(remaining).map_or(chunk_length, |remaining| remaining.min(chunk_length))
    }

    /// When the next byte may leave, counted from the start of the test. Late wake-ups are
    /// caught up, so they do not lower the average rate.
    pub fn send_offset(&self, sent: u64) -> Duration {
        self.rate_bps.map_or(Duration::ZERO, |rate| {
            Duration::try_from_secs_f64(sent as f64 * 8.0 / rate as f64).unwrap_or(Duration::MAX)
        })
    }
}
