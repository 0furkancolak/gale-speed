use std::collections::BTreeMap;
use std::time::Duration;

use crate::protocol::{SenderStats, TcpReport, UdpReport};
use crate::settings::Direction;

#[cfg(test)]
mod tests;

/// Results of every stream, by direction and number.
type ByStream<T> = BTreeMap<(Direction, u8), T>;

#[derive(Debug, Default)]
pub struct Results {
    /// Measured by the receiving sides.
    pub tcp: ByStream<TcpReport>,
    pub udp: ByStream<UdpReport>,
    /// Counted by the sending sides.
    pub senders: ByStream<SenderStats>,
}

impl Results {
    pub fn tcp_streams(&self, direction: Direction) -> Vec<TcpReport> {
        of_direction(&self.tcp, direction)
    }

    pub fn udp_streams(&self, direction: Direction) -> Vec<UdpReport> {
        of_direction(&self.udp, direction)
    }

    pub fn senders(&self, direction: Direction) -> Vec<SenderStats> {
        of_direction(&self.senders, direction)
    }
}

fn of_direction<T: Copy>(streams: &ByStream<T>, direction: Direction) -> Vec<T> {
    streams.iter().filter(|((own, _), _)| *own == direction).map(|(_, value)| *value).collect()
}

/// The streams ran next to each other, so the slowest one gives the time.
pub fn total_tcp(streams: &[TcpReport]) -> TcpReport {
    streams.iter().fold(TcpReport::default(), |sum, stream| TcpReport {
        arrived: sum.arrived.saturating_add(stream.arrived),
        timed: sum.timed.saturating_add(stream.timed),
        elapsed: sum.elapsed.max(stream.elapsed),
    })
}

/// Adds the counts up and takes the average jitter.
pub fn total_udp(streams: &[UdpReport]) -> UdpReport {
    let mut total = streams.iter().fold(UdpReport::default(), |sum, stream| UdpReport {
        received: sum.received.saturating_add(stream.received),
        received_bytes: sum.received_bytes.saturating_add(stream.received_bytes),
        lost: sum.lost.saturating_add(stream.lost),
        reordered: sum.reordered.saturating_add(stream.reordered),
        duplicates: sum.duplicates.saturating_add(stream.duplicates),
        jitter: sum.jitter.saturating_add(stream.jitter),
    });
    total.jitter = average(total.jitter, streams.len());
    total
}

/// Only complete when the system gave a number for every stream.
pub fn total_senders(streams: &[SenderStats]) -> SenderStats {
    let round_trip = streams.iter().map(|stream| stream.round_trip).sum::<Option<Duration>>();
    SenderStats {
        retransmits: streams.iter().map(|stream| stream.retransmits).sum(),
        round_trip: round_trip.map(|sum| average(sum, streams.len())),
    }
}

fn average(sum: Duration, count: usize) -> Duration {
    u32::try_from(count).ok().and_then(|count| sum.checked_div(count)).unwrap_or_default()
}
