use std::time::Duration;

use crate::protocol::UdpReport;

#[cfg(test)]
mod tests;

/// Packets later than this many sequence numbers can no longer be told from duplicates.
const HISTORY_LENGTH: u64 = 8192;
/// Smoothing divisor of the jitter estimate in RFC 3550, section 6.4.1.
const JITTER_SMOOTHING: f64 = 16.0;

/// Running statistics about the packets that arrived.
pub struct Arrivals {
    received: u64,
    reordered: u64,
    duplicates: u64,
    next_expected: u64,
    jitter_secs: f64,
    previous_transit_secs: Option<f64>,
    /// Slot `sequence % HISTORY_LENGTH` holds the last sequence number seen there.
    history: Vec<Option<u64>>,
}

impl Arrivals {
    pub fn new() -> Self {
        Self {
            received: 0,
            reordered: 0,
            duplicates: 0,
            next_expected: 0,
            jitter_secs: 0.0,
            previous_transit_secs: None,
            history: vec![None; HISTORY_LENGTH as usize],
        }
    }

    pub fn record(&mut self, sequence: u64, sent_at: Duration, arrived_at: Duration) {
        let is_too_old = sequence + HISTORY_LENGTH < self.next_expected;
        if is_too_old {
            return;
        }
        let slot = &mut self.history[(sequence % HISTORY_LENGTH) as usize];
        if *slot == Some(sequence) {
            self.duplicates += 1;
            return;
        }
        *slot = Some(sequence);
        self.received += 1;
        if sequence < self.next_expected {
            self.reordered += 1;
        } else {
            self.next_expected = sequence + 1;
        }
        self.update_jitter(sent_at, arrived_at);
    }

    /// Only differences between transit times are used, so the two clocks need not agree.
    fn update_jitter(&mut self, sent_at: Duration, arrived_at: Duration) {
        let transit_secs = arrived_at.as_secs_f64() - sent_at.as_secs_f64();
        if let Some(previous) = self.previous_transit_secs.replace(transit_secs) {
            let change = (transit_secs - previous).abs();
            self.jitter_secs += (change - self.jitter_secs) / JITTER_SMOOTHING;
        }
    }

    /// Returns `None` when the claimed number of sent packets contradicts what arrived.
    pub fn report(&self, sent: u64, payload_bytes: u16) -> Option<UdpReport> {
        if sent < self.next_expected {
            return None;
        }
        Some(UdpReport {
            received: self.received,
            received_bytes: self.received * u64::from(payload_bytes),
            lost: sent - self.received,
            reordered: self.reordered,
            duplicates: self.duplicates,
            jitter: Duration::try_from_secs_f64(self.jitter_secs).unwrap_or(Duration::MAX),
        })
    }
}
