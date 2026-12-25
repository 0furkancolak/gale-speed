use super::*;
use crate::latency::LatencySummary;
use crate::protocol::TcpReport;
use crate::session::results::Results;
use crate::settings::{TcpSettings, TestSettings, Traffic};

const SECOND: Duration = Duration::from_secs(1);

fn latency(average_ms: u64, variation_ms: u64) -> Option<LatencySummary> {
    let average = Duration::from_millis(average_ms);
    let variation = Duration::from_millis(variation_ms);
    Some(LatencySummary { samples: 10, min: average, average, p95: average, variation })
}

fn report(direction: Direction, mbps: u64, loaded_ms: u64) -> TestReport {
    let bytes = mbps * 1_000_000 / 8;
    let mut results = Results::default();
    let stream = TcpReport { arrived: bytes, timed: bytes, elapsed: SECOND };
    results.tcp.insert((direction, 0), stream);
    TestReport {
        settings: TestSettings {
            transport: Transport::Tcp(TcpSettings::default()),
            traffic: Traffic::OneWay(direction),
            duration_secs: 1,
            omit_secs: 0,
            parallel: 1,
        },
        server: ([127, 0, 0, 1], 1).into(),
        intervals: Vec::new(),
        idle_latency: latency(10, 0),
        loaded_latency: latency(loaded_ms, 2),
        results,
    }
}

fn verdicts(reports: &[TestReport]) -> Vec<Verdict> {
    Assessment::of(reports).unwrap().verdicts.into_iter().map(|(_, verdict)| verdict).collect()
}

#[test]
fn grade_follows_the_added_latency() {
    let grade = |added_ms| Grade::for_added_latency(Duration::from_millis(added_ms));
    let expected = [
        (0, Grade::APlus),
        (4, Grade::APlus),
        (5, Grade::A),
        (30, Grade::B),
        (60, Grade::C),
        (200, Grade::D),
        (400, Grade::F),
        (60_000, Grade::F),
    ];
    for (added_ms, expected) in expected {
        assert_eq!(grade(added_ms), expected, "{added_ms} ms");
    }
}

#[test]
fn a_fast_and_calm_line_is_good_for_everything() {
    let reports = [report(Direction::Upload, 50, 20), report(Direction::Download, 100, 15)];
    assert_eq!(Assessment::of(&reports).unwrap().grade(), Some(Grade::A));
    assert_eq!(verdicts(&reports), [Verdict::Suitable; 3]);
}

#[test]
fn the_worst_direction_decides() {
    let reports = [report(Direction::Upload, 2, 300), report(Direction::Download, 100, 15)];
    let assessment = Assessment::of(&reports).unwrap();
    assert_eq!(assessment.added_latency, Some(Duration::from_millis(290)));
    let expected =
        [Verdict::Unsuitable("upload speed"), Verdict::Unsuitable("latency under load"), Verdict::Suitable];
    assert_eq!(verdicts(&reports), expected);
}

#[test]
fn an_unmeasured_direction_is_unknown_and_not_guessed() {
    let expected = [Verdict::Unknown("upload speed"), Verdict::Unknown("upload speed"), Verdict::Suitable];
    assert_eq!(verdicts(&[report(Direction::Download, 100, 15)]), expected);
}

#[test]
fn too_few_answers_under_load_give_no_grade() {
    let mut few = report(Direction::Download, 100, 15);
    few.loaded_latency = few.loaded_latency.map(|latency| LatencySummary { samples: 4, ..latency });
    let assessment = Assessment::of(&[few]).unwrap();
    assert_eq!(assessment.grade(), None);
}

#[test]
fn a_limited_test_is_not_assessed() {
    let mut limited = report(Direction::Download, 100, 15);
    let tcp = TcpSettings { rate_bps: Some(1_000_000), ..TcpSettings::default() };
    limited.settings.transport = Transport::Tcp(tcp);
    assert_eq!(Assessment::of(&[limited]), None);
}
