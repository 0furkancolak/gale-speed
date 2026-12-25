use std::time::Duration;

use crate::settings::UdpSettings;

#[cfg(test)]
mod tests;

/// Computes send times from the start of the test instead of from the previous packet, so
/// late wake-ups are caught up and do not lower the average rate.
pub struct Pacing {
    seconds_per_packet: f64,
    packet_limit: u64,
}

impl Pacing {
    pub fn new(settings: &UdpSettings, duration: Duration) -> Self {
        let bits_per_packet = u64::from(settings.payload_bytes) * 8;
        let whole_packets = settings.rate_bps * duration.as_secs() / bits_per_packet;
        Self {
            seconds_per_packet: bits_per_packet as f64 / settings.rate_bps as f64,
            packet_limit: whole_packets.max(1),
        }
    }

    /// Returns `None` once another packet would exceed the target rate for the whole test.
    /// The first packet is always allowed, because a test without packets measures nothing.
    pub fn send_offset(&self, sequence: u64) -> Option<Duration> {
        (sequence < self.packet_limit)
            .then(|| Duration::from_secs_f64(self.seconds_per_packet * sequence as f64))
    }
}
