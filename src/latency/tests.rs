use super::*;

fn millis(values: &[u64]) -> Vec<Duration> {
    values.iter().map(|&value| Duration::from_millis(value)).collect()
}

#[test]
fn summarizes_known_round_trips() {
    let summary = summarize(&millis(&[10, 30, 20, 40])).unwrap();
    assert_eq!(summary.samples, 4);
    assert_eq!(summary.min, Duration::from_millis(10));
    assert_eq!(summary.average, Duration::from_millis(25));
    assert_eq!(summary.p95, Duration::from_millis(40));
    assert_eq!(summary.variation, Duration::from_millis(50) / 3);
}

#[test]
fn p95_leaves_out_the_slowest_twentieth() {
    let round_trips: Vec<u64> = (1..=100).rev().collect();
    assert_eq!(summarize(&millis(&round_trips)).unwrap().p95, Duration::from_millis(95));
}

#[test]
fn nothing_measured_gives_no_summary() {
    assert_eq!(summarize(&[]), None);
}

#[test]
fn single_sample_has_no_variation() {
    let summary = summarize(&millis(&[7])).unwrap();
    assert_eq!((summary.p95, summary.variation), (Duration::from_millis(7), Duration::ZERO));
}

#[test]
fn samples_belong_to_the_phase_of_their_ping() {
    let start = Instant::now();
    let mut pinger = Pinger::default();
    for (id, phase) in [Phase::Idle, Phase::Omitted, Phase::Loaded].into_iter().enumerate() {
        pinger.unanswered.push_back(Ping { id: id as u64, phase, sent_at: start });
    }
    for id in 0..3 {
        pinger.record_pong(id, start + Duration::from_millis(id + 1)).unwrap();
    }
    assert_eq!(pinger.idle().unwrap().min, Duration::from_millis(1));
    assert_eq!(pinger.loaded().unwrap().min, Duration::from_millis(3));
    assert_eq!(pinger.loaded().unwrap().samples, 1);
}

#[test]
fn unexpected_pong_is_refused() {
    let mut pinger = Pinger::default();
    assert!(pinger.record_pong(0, Instant::now()).is_err());
    pinger.unanswered.push_back(Ping { id: 1, phase: Phase::Loaded, sent_at: Instant::now() });
    assert!(pinger.record_pong(2, Instant::now()).is_err());
}
