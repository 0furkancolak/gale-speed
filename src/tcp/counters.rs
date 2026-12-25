use std::net::TcpStream;

use tcp_info_analogs::{TcpInfoExt, TcpMetrics};

use crate::protocol::SenderStats;

/// Follows the system's own counters for one stream. Where the system has none, the values
/// stay empty and the test goes on.
#[derive(Default)]
pub struct Counters {
    first: Option<TcpMetrics>,
}

impl Counters {
    /// Retransmissions before this moment do not count. Later calls change nothing.
    pub fn begin(&mut self, stream: &TcpStream) {
        if self.first.is_none() {
            self.first = stream.tcp_metrics().ok();
        }
    }

    pub fn finish(&self, stream: &TcpStream) -> SenderStats {
        let last = stream.tcp_metrics().ok();
        let retransmits = |metrics: &Option<TcpMetrics>| metrics.as_ref()?.retransmit_packets;
        SenderStats {
            retransmits: retransmits(&last)
                .zip(retransmits(&self.first))
                .map(|(last, first)| last.saturating_sub(first)),
            round_trip: last.map(|metrics| metrics.rtt),
        }
    }
}
