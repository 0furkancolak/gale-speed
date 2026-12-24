use super::*;

const TEST_DURATION: Duration = Duration::from_secs(2);

/// Runs a test of `TEST_DURATION` and reports 1000 bits at each of the given moments.
fn lines_after_ticks(ticks_millis: &[u64]) -> Vec<String> {
    let mut output = Vec::new();
    let mut progress = Progress::new(&mut output, TEST_DURATION);
    let start = Instant::now();
    progress.restart(start);
    for &tick in ticks_millis {
        progress.add_bytes(125);
        progress.print_if_due(start + Duration::from_millis(tick)).unwrap();
    }
    let text = String::from_utf8(output).unwrap();
    text.lines().map(str::to_owned).collect()
}

#[test]
fn prints_one_line_per_elapsed_interval() {
    let lines = lines_after_ticks(&[900, 1000, 2000]);
    assert_eq!(lines.len(), 2);
    assert!(lines[0].contains("0.0 -   1.0 s") && lines[0].contains("2.00 kbit/s"));
    assert!(lines[1].contains("1.0 -   2.0 s") && lines[1].contains("1.00 kbit/s"));
}

#[test]
fn last_interval_may_be_shorter() {
    let lines = lines_after_ticks(&[1500, 2000]);
    assert!(lines[1].contains("1.5 -   2.0 s"));
}

#[test]
fn tiny_leftover_gets_no_line() {
    assert_eq!(lines_after_ticks(&[1900, 2000]).len(), 1);
}

#[test]
fn nothing_is_printed_after_the_test_duration() {
    assert_eq!(lines_after_ticks(&[1000, 2000, 3000, 4000]).len(), 2);
}

#[test]
fn late_tick_does_not_stretch_the_last_interval() {
    let lines = lines_after_ticks(&[1000, 2090]);
    assert!(lines[1].contains("1.0 -   2.0 s"));
}
