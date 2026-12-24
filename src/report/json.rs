use std::time::Duration;

use super::{TestReport, millis};
use crate::format::{bits_per_second, percentage, total_bytes};
use crate::json::Json;
use crate::latency::LatencySummary;
use crate::progress::Interval;
use crate::protocol::UdpReport;
use crate::settings::{Direction, Transport, UdpSettings};

pub fn success(reports: &[TestReport]) -> Json {
    document("tests", Json::List(reports.iter().map(test).collect()))
}

pub fn failure(message: &str) -> Json {
    document("error", Json::text(message))
}

fn document(name: &'static str, content: Json) -> Json {
    Json::Object(vec![
        ("program", Json::text(env!("CARGO_PKG_NAME"))),
        ("version", Json::text(env!("CARGO_PKG_VERSION"))),
        (name, content),
    ])
}

fn test(report: &TestReport) -> Json {
    let settings = &report.settings;
    let mut members = vec![
        ("protocol", Json::text(settings.transport.to_string().to_lowercase())),
        ("direction", Json::text(settings.traffic)),
        ("server", Json::text(report.server)),
        ("duration_seconds", Json::Integer(settings.duration_secs.into())),
        ("omitted_seconds", Json::Integer(settings.omit_secs.into())),
        ("parallel", Json::Integer(settings.parallel.into())),
    ];
    if let Transport::Udp(udp) = settings.transport {
        members.push(("target_bits_per_second", Json::Integer(udp.rate_bps)));
        members.push(("payload_bytes", Json::Integer(udp.payload_bytes.into())));
    }
    for &direction in settings.traffic.directions() {
        let name = match direction {
            Direction::Upload => "upload",
            Direction::Download => "download",
        };
        members.push((name, direction_result(report, direction)));
    }
    members.push(("latency", latency(report)));
    members.push(("intervals", Json::List(report.intervals.iter().map(interval).collect())));
    Json::Object(members)
}

fn direction_result(report: &TestReport, direction: Direction) -> Json {
    let duration = report.settings.duration();
    match (report.settings.transport, report.results.udp.get(&direction)) {
        (Transport::Udp(udp), Some(measured)) => udp_result(udp, measured, duration),
        _ => tcp_result(&report.results.tcp_bytes(direction), duration),
    }
}

fn tcp_result(streams: &[u64], duration: Duration) -> Json {
    let amount = |bytes: u64| vec![("bytes", Json::Integer(bytes)), rate(bytes, duration)];
    let mut members = amount(total_bytes(streams));
    let streams = streams.iter().map(|&bytes| Json::Object(amount(bytes))).collect();
    members.push(("streams", Json::List(streams)));
    Json::Object(members)
}

fn udp_result(udp: UdpSettings, measured: &UdpReport, duration: Duration) -> Json {
    let sent = measured.sent();
    let sent_bytes = sent.saturating_mul(udp.payload_bytes.into());
    Json::Object(vec![
        ("bytes", Json::Integer(measured.received_bytes)),
        rate(measured.received_bytes, duration),
        ("sent_bits_per_second", Json::Number(bits_per_second(sent_bytes, duration).round())),
        ("packets_sent", Json::Integer(sent)),
        ("packets_received", Json::Integer(measured.received)),
        ("packets_lost", Json::Integer(measured.lost)),
        ("lost_percent", rounded(percentage(measured.lost, sent))),
        ("packets_reordered", Json::Integer(measured.reordered)),
        ("packets_duplicated", Json::Integer(measured.duplicates)),
        ("jitter_ms", rounded(millis(measured.jitter))),
    ])
}

fn latency(report: &TestReport) -> Json {
    Json::Object(vec![
        ("idle", latency_summary(report.idle_latency)),
        ("loaded", latency_summary(report.loaded_latency)),
    ])
}

fn latency_summary(latency: Option<LatencySummary>) -> Json {
    let Some(latency) = latency else {
        return Json::Null;
    };
    Json::Object(vec![
        ("samples", Json::Integer(latency.samples as u64)),
        ("min_ms", rounded(millis(latency.min))),
        ("average_ms", rounded(millis(latency.average))),
        ("p95_ms", rounded(millis(latency.p95))),
        ("variation_ms", rounded(millis(latency.variation))),
    ])
}

fn interval(interval: &Interval) -> Json {
    Json::Object(vec![
        ("direction", Json::text(interval.direction)),
        ("from_seconds", rounded(interval.from.as_secs_f64())),
        ("to_seconds", rounded(interval.to.as_secs_f64())),
        ("bytes", Json::Integer(interval.bytes)),
        rate(interval.bytes, interval.to - interval.from),
        ("omitted", Json::Bool(interval.is_omitted)),
    ])
}

fn rate(bytes: u64, duration: Duration) -> (&'static str, Json) {
    ("bits_per_second", Json::Number(bits_per_second(bytes, duration).round()))
}

/// Three decimals are finer than any of these measurements.
fn rounded(value: f64) -> Json {
    Json::Number((value * 1000.0).round() / 1000.0)
}
