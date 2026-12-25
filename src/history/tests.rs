use super::*;

fn run(upload: u64, loss: Option<f64>) -> String {
    let loss = loss.map_or(String::new(), |loss| format!(",\"lost_percent\":{loss}"));
    format!(
        "{{\"time\":\"2026-12-25T00:00:00Z\",\"tests\":[{{\"protocol\":\"udp\",\"direction\":\"upload\",\
         \"server\":\"127.0.0.1:1\",\"upload\":{{\"bits_per_second\":{upload}{loss}}},\
         \"latency\":{{\"idle\":{{\"average_ms\":2.0}},\"loaded\":null}}}}]}}"
    )
}

#[test]
fn compares_what_both_runs_measured() {
    let before = parse_run(&run(1_000_000, Some(0.0))).unwrap();
    let after = parse_run(&run(1_500_000, Some(2.5))).unwrap();
    let lines = comparison_lines(&before.metrics, &after.metrics);
    assert_eq!(lines.len(), 3, "{lines:?}");
    assert!(lines[0].contains("UDP upload") && lines[0].ends_with("+50.0%"), "{lines:?}");
    assert!(lines[1].contains("loss") && lines[1].ends_with("+2.50 points"), "{lines:?}");
    assert!(lines[2].contains("Latency idle") && lines[2].ends_with("+0.0%"), "{lines:?}");
    let without_loss = parse_run(&run(1, None)).unwrap();
    assert_eq!(comparison_lines(&before.metrics, &without_loss.metrics).len(), 2);
}

#[test]
fn foreign_and_broken_files_are_refused() {
    for text in ["", "{", "[]", "{\"tests\":[]}", "{\"tests\":[{}],\"time\":5}"] {
        assert!(parse_run(text).is_none(), "{text}");
    }
}

#[test]
fn text_from_files_cannot_control_the_terminal() {
    assert_eq!(printable("a\u{1b}[2J\nb"), "a[2Jb");
    assert_eq!(printable(&"x".repeat(1000)).len(), LONGEST_TEXT);
}
