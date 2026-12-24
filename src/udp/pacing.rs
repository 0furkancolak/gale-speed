use std::time::Duration;

use crate::settings::UdpSettings;

#[cfg(test)]
mod tests;

/// Computes send times from the start of the test instead of from the previous packet, so
/// late wake-ups are caught up and do not lower the average rate.
pub struct Pacing {
    seconds_per_packet: f64,
}

impl Pacing {
    pub fn new(settings: &UdpSettings) -> Self {
        let bits_per_packet = f64::from(settings.payload_bytes) * 8.0;
        Self { seconds_per_packet: bits_per_packet / settings.rate_bps as f64 }
    }

    pub fn send_offset(&self, sequence: u64) -> Duration {
        Duration::from_secs_f64(self.seconds_per_packet * sequence as f64)
    }
}
