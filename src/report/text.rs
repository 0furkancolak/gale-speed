use std::net::SocketAddr;

use super::{TestReport, millis, title};
use crate::format;
use crate::latency::LatencySummary;
use crate::progress::Interval;
use crate::protocol::{SenderStats, TcpReport, UdpReport};
use crate::session::results::{total_senders, total_tcp, total_udp};
use crate::settings::{Direction, TcpSettings, TestSettings, Traffic, Transport, UdpSettings};

pub fn heading(settings: &TestSettings, server: SocketAddr) -> String {
    let traffic = match settings.traffic {
        Traffic::OneWay(direction) => direction.to_string(),
        Traffic::BothWays => "upload and download at the same time".to_owned(),
    };
    let mut details = Vec::new();
    if settings.omit_secs > 0 {
        details.push(format!(" after {} s that are not counted", settings.omit_secs));
    }
    if settings.parallel > 1 {
        details.push(format!(", {} parallel streams", settings.parallel));
    }
    details.extend(transport_details(settings.transport));
    let (transport, duration) = (settings.transport, settings.duration_secs);
    let length = match settings.transport.amount_bytes() {
        Some(amount) => format!("{} in at most {duration} s", format::size(amount)),
        None => format!("{duration} s"),
    };
    format!("{transport} {traffic} with {server}, {length}{}", details.concat())
}

fn transport_details(transport: Transport) -> Vec<String> {
    let target = |rate_bps: u64| format!(", target {}", format::rate(rate_bps as f64));
    match transport {
        Transport::Udp(udp) => {
            vec![target(udp.rate_bps), format!(", {} byte packets", udp.payload_bytes)]
        }
        Transport::Tcp(tcp) => {
            let buffer = |bytes| format!(", {} buffers", format::size(u64::from(bytes)));
            [tcp.rate_bps.map(target), tcp.buffer_bytes.map(buffer)].into_iter().flatten().collect()
        }
    }
}

pub fn queue_line(position: u64) -> String {
    format!("Waiting for the server, place {position} in its queue")
}

pub fn interval_line(settings: &TestSettings, interval: &Interval) -> String {
    let label = match settings.traffic {
        Traffic::OneWay(_) => String::new(),
        Traffic::BothWays => format!("{:<8}", interval.direction.to_string()),
    };
    let speed = format::bits_per_second(interval.bytes, interval.to - interval.from);
    format!(
        "  {label}{:6.1} - {:5.1} s  {:>11}  {:>13}{}",
        interval.from.as_secs_f64(),
        interval.to.as_secs_f64(),
        format::size(interval.bytes),
        format::rate(speed),
        if interval.is_omitted { "  (not counted)" } else { "" },
    )
}

/// The lines printed after a test.
pub fn summary(report: &TestReport) -> Vec<String> {
    let mut lines = Vec::new();
    for &direction in report.settings.traffic.directions() {
        let direction_lines = direction_summary(report, direction);
        match report.settings.traffic {
            Traffic::OneWay(_) => lines.extend(direction_lines),
            Traffic::BothWays => {
                lines.push(format!("  {}:", title(direction)));
                lines.extend(direction_lines.iter().map(|line| format!("  {line}")));
            }
        }
    }
    lines.extend(latency_lines(report));
    lines
}

fn direction_summary(report: &TestReport, direction: Direction) -> Vec<String> {
    match report.settings.transport {
        Transport::Tcp(tcp) => tcp_summary(report, tcp, direction),
        Transport::Udp(udp) => udp_summary(report, udp, direction),
    }
}

fn tcp_summary(report: &TestReport, tcp: TcpSettings, direction: Direction) -> Vec<String> {
    let (streams, senders) = (report.results.tcp_streams(direction), report.results.senders(direction));
    let mut lines = Vec::new();
    if streams.len() > 1 {
        let numbered = streams.iter().zip(&senders).zip(1..);
        lines.extend(numbered.map(|((stream, sender), number)| {
            format!("  Stream {number}: {}{}", describe_tcp(stream), describe_sender(sender))
        }));
    }
    let total = total_tcp(&streams);
    lines.push(format!("  Summary: {}", describe_tcp(&total)));
    let sender = describe_sender(&total_senders(&senders));
    if !sender.is_empty() {
        lines.push(format!("  Sender's system: {}", sender.trim_start_matches([',', ' '])));
    }
    if tcp.amount_bytes.is_some_and(|amount| total.arrived < amount) {
        lines.push("  The time ran out before everything had arrived".to_owned());
    }
    lines
}

fn describe_tcp(measured: &TcpReport) -> String {
    let speed = format::rate(format::bits_per_second(measured.timed, measured.elapsed));
    let seconds = measured.elapsed.as_secs_f64();
    format!("{} received in {seconds:.2} s, {speed}", format::size(measured.arrived))
}

/// Starts with a comma, or is empty where the system gave no numbers.
fn describe_sender(sender: &SenderStats) -> String {
    let round_trip = sender.round_trip.map(|time| format!(", RTT {:.2} ms", millis(time)));
    let retransmits = match sender.retransmits {
        Some(count) => Some(format!(", {count} retransmitted")),
        // Windows counts bytes instead of packets.
        None => round_trip.is_some().then(|| ", retransmissions not counted".to_owned()),
    };
    [retransmits, round_trip].into_iter().flatten().collect()
}

fn udp_summary(report: &TestReport, udp: UdpSettings, direction: Direction) -> Vec<String> {
    let streams = report.results.udp_streams(direction);
    let mut lines = Vec::new();
    if streams.len() > 1 {
        lines.extend(streams.iter().zip(1..).map(|(stream, number)| {
            format!("  Stream {number}: {}, jitter {:.3} ms", describe_loss(stream), millis(stream.jitter))
        }));
    }
    let total = total_udp(&streams);
    let speed = |bytes| format::rate(format::bits_per_second(bytes, report.settings.duration()));
    let sent_bytes = total.sent().saturating_mul(udp.payload_bytes.into());
    lines.extend([
        format!("  Summary: {} sent, {} received", speed(sent_bytes), speed(total.received_bytes)),
        format!("  {}", describe_loss(&total)),
        format!(
            "  Reordered {}, duplicates {}, jitter {:.3} ms",
            total.reordered,
            total.duplicates,
            millis(total.jitter),
        ),
    ]);
    lines
}

fn describe_loss(measured: &UdpReport) -> String {
    let sent = measured.sent();
    format!("Lost {} of {sent} packets ({:.2}%)", measured.lost, format::percentage(measured.lost, sent))
}

fn latency_lines(report: &TestReport) -> Vec<String> {
    let mut lines = vec![
        latency_line("Latency idle:", report.idle_latency),
        latency_line("Latency under load:", report.loaded_latency),
    ];
    if let (Some(idle), Some(loaded)) = (report.idle_latency, report.loaded_latency) {
        let added = millis(loaded.average) - millis(idle.average);
        lines.push(format!("  Average latency added by the load: {added:+.2} ms"));
    }
    lines
}

pub fn latency_line(label: &str, latency: Option<LatencySummary>) -> String {
    let Some(latency) = latency else {
        return format!("  {label:<19} no answer in time");
    };
    format!(
        "  {label:<19} min {:.2}, average {:.2}, p95 {:.2}, variation {:.2} ms ({} samples)",
        millis(latency.min),
        millis(latency.average),
        millis(latency.p95),
        millis(latency.variation),
        latency.samples,
    )
}
