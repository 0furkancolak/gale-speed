use std::time::{Duration, SystemTime};

use super::assessment::assessment_json;
use super::{TestReport, millis};
use crate::assessment::Assessment;
use crate::format::{bits_per_second, percentage};
use crate::json::Json;
use crate::latency::LatencySummary;
use crate::progress::Interval;
use crate::protocol::{SenderStats, TcpReport, UdpReport};
use crate::session::results::{total_senders, total_tcp, total_udp};
use crate::settings::{Direction, Transport, UdpSettings};
use crate::timestamp::utc;

pub fn success(reports: &[TestReport], assessment: Option<&Assessment>) -> Json {
    document(vec![
        ("assessment", assessment_json(assessment)),
        ("tests", Json::List(reports.iter().map(test).collect())),
    ])
}

pub fn failure(message: &str) -> Json {
    document(vec![("error", Json::text(message))])
}

fn document(content: Vec<(&'static str, Json)>) -> Json {
    let origin = [
        ("program", Json::text(env!("CARGO_PKG_NAME"))),
        ("version", Json::text(env!("CARGO_PKG_VERSION"))),
        ("time", Json::text(utc(SystemTime::now()))),
    ];
    Json::Object(origin.into_iter().chain(content).collect())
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
    members.extend(transport_settings(settings.transport));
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

fn transport_settings(transport: Transport) -> Vec<(&'static str, Json)> {
    let chosen = |number: Option<u64>| number.map_or(Json::Null, Json::Integer);
    match transport {
        Transport::Tcp(tcp) => vec![
            ("target_bits_per_second", chosen(tcp.rate_bps)),
            ("buffer_bytes", chosen(tcp.buffer_bytes.map(u64::from))),
            ("amount_bytes", chosen(tcp.amount_bytes)),
        ],
        Transport::Udp(udp) => vec![
            ("target_bits_per_second", Json::Integer(udp.rate_bps)),
            ("payload_bytes", Json::Integer(udp.payload_bytes.into())),
        ],
    }
}

fn direction_result(report: &TestReport, direction: Direction) -> Json {
    match report.settings.transport {
        Transport::Tcp(_) => tcp_result(report, direction),
        Transport::Udp(udp) => udp_result(report, udp, direction),
    }
}

fn tcp_result(report: &TestReport, direction: Direction) -> Json {
    let (streams, senders) = (report.results.tcp_streams(direction), report.results.senders(direction));
    let mut members = tcp_members(total_tcp(&streams), total_senders(&senders));
    let streams = streams.into_iter().zip(senders);
    let streams = streams.map(|(stream, sender)| Json::Object(tcp_members(stream, sender))).collect();
    members.push(("streams", Json::List(streams)));
    Json::Object(members)
}

fn tcp_members(measured: TcpReport, sender: SenderStats) -> Vec<(&'static str, Json)> {
    vec![
        ("bytes", Json::Integer(measured.arrived)),
        ("seconds", Json::rounded(measured.elapsed.as_secs_f64())),
        rate(measured.timed, measured.elapsed),
        ("retransmits", sender.retransmits.map_or(Json::Null, Json::Integer)),
        ("rtt_ms", sender.round_trip.map_or(Json::Null, |time| Json::rounded(millis(time)))),
    ]
}

fn udp_result(report: &TestReport, udp: UdpSettings, direction: Direction) -> Json {
    let duration = report.settings.duration();
    let streams = report.results.udp_streams(direction);
    let mut members = udp_members(udp, &total_udp(&streams), duration);
    let streams = streams.iter().map(|stream| Json::Object(udp_members(udp, stream, duration))).collect();
    members.push(("streams", Json::List(streams)));
    Json::Object(members)
}

fn udp_members(udp: UdpSettings, measured: &UdpReport, duration: Duration) -> Vec<(&'static str, Json)> {
    let sent = measured.sent();
    let sent_bytes = sent.saturating_mul(udp.payload_bytes.into());
    vec![
        ("bytes", Json::Integer(measured.received_bytes)),
        rate(measured.received_bytes, duration),
        ("sent_bits_per_second", Json::Number(bits_per_second(sent_bytes, duration).round())),
        ("packets_sent", Json::Integer(sent)),
        ("packets_received", Json::Integer(measured.received)),
        ("packets_lost", Json::Integer(measured.lost)),
        ("lost_percent", Json::rounded(percentage(measured.lost, sent))),
        ("packets_reordered", Json::Integer(measured.reordered)),
        ("packets_duplicated", Json::Integer(measured.duplicates)),
        ("jitter_ms", Json::rounded(millis(measured.jitter))),
    ]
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
        ("min_ms", Json::rounded(millis(latency.min))),
        ("average_ms", Json::rounded(millis(latency.average))),
        ("p95_ms", Json::rounded(millis(latency.p95))),
        ("variation_ms", Json::rounded(millis(latency.variation))),
    ])
}

fn interval(interval: &Interval) -> Json {
    Json::Object(vec![
        ("direction", Json::text(interval.direction)),
        ("from_seconds", Json::rounded(interval.from.as_secs_f64())),
        ("to_seconds", Json::rounded(interval.to.as_secs_f64())),
        ("bytes", Json::Integer(interval.bytes)),
        rate(interval.bytes, interval.to - interval.from),
        ("omitted", Json::Bool(interval.is_omitted)),
    ])
}

fn rate(bytes: u64, duration: Duration) -> (&'static str, Json) {
    ("bits_per_second", Json::Number(bits_per_second(bytes, duration).round()))
}
