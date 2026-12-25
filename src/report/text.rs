use std::net::SocketAddr;

use super::{TestReport, millis, title};
use crate::format::{self, total_bytes};
use crate::latency::LatencySummary;
use crate::progress::Interval;
use crate::protocol::UdpReport;
use crate::settings::{Direction, TestSettings, Traffic, Transport, UdpSettings};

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
    if let Transport::Udp(udp) = settings.transport {
        let target = format::rate(udp.rate_bps as f64);
        details.push(format!(", target {target}, {} byte packets", udp.payload_bytes));
    }
    let (transport, duration) = (settings.transport, settings.duration_secs);
    format!("{transport} {traffic} with {server}, {duration} s{}", details.concat())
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
    match (report.settings.transport, report.results.udp.get(&direction)) {
        (Transport::Udp(udp), Some(udp_report)) => udp_summary(report, udp, udp_report),
        _ => tcp_summary(report, &report.results.tcp_bytes(direction)),
    }
}

fn tcp_summary(report: &TestReport, streams: &[u64]) -> Vec<String> {
    let duration = report.settings.duration();
    let describe = |bytes: u64| {
        let speed = format::rate(format::bits_per_second(bytes, duration));
        format!("{} received in {:.2} s, {speed}", format::size(bytes), duration.as_secs_f64())
    };
    let mut lines = Vec::new();
    if streams.len() > 1 {
        let numbered = streams.iter().zip(1..);
        lines.extend(numbered.map(|(bytes, number)| format!("  Stream {number}: {}", describe(*bytes))));
    }
    lines.push(format!("  Summary: {}", describe(total_bytes(streams))));
    lines
}

fn udp_summary(report: &TestReport, udp: UdpSettings, measured: &UdpReport) -> Vec<String> {
    let duration = report.settings.duration();
    let sent = measured.sent();
    let sent_bytes = sent.saturating_mul(udp.payload_bytes.into());
    vec![
        format!(
            "  Summary: {} sent, {} received",
            format::rate(format::bits_per_second(sent_bytes, duration)),
            format::rate(format::bits_per_second(measured.received_bytes, duration)),
        ),
        format!(
            "  Lost {} of {sent} packets ({:.2}%)",
            measured.lost,
            format::percentage(measured.lost, sent),
        ),
        format!(
            "  Reordered {}, duplicates {}, jitter {:.3} ms",
            measured.reordered,
            measured.duplicates,
            millis(measured.jitter),
        ),
    ]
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

fn latency_line(label: &str, latency: Option<LatencySummary>) -> String {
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
