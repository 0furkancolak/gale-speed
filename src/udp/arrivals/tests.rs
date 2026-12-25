use super::*;

const PAYLOAD_BYTES: u16 = 100;

fn millis(count: u64) -> Duration {
    Duration::from_millis(count)
}

fn report_for(sequences: &[u64], sent: u64) -> UdpReport {
    let mut arrivals = Arrivals::new();
    for &sequence in sequences {
        arrivals.record(sequence, millis(sequence), millis(sequence));
    }
    arrivals.report(sent, PAYLOAD_BYTES).unwrap()
}

#[test]
fn complete_stream_has_no_defects() {
    let report = report_for(&[0, 1, 2, 3], 4);
    assert_eq!((report.received, report.lost, report.reordered), (4, 0, 0));
    assert_eq!(report.duplicates, 0);
    assert_eq!(report.received_bytes, 400);
    assert_eq!(report.jitter, Duration::ZERO);
}

#[test]
fn counts_losses_in_the_middle_and_at_the_end() {
    assert_eq!(report_for(&[0, 2, 3], 6).lost, 3);
}

#[test]
fn late_packet_is_reordered_and_not_lost() {
    let report = report_for(&[0, 2, 3, 1, 4], 5);
    assert_eq!((report.lost, report.reordered), (0, 1));
}

#[test]
fn duplicate_does_not_hide_a_loss() {
    let report = report_for(&[0, 1, 1, 3], 4);
    assert_eq!((report.lost, report.duplicates), (1, 1));
    assert_eq!(report.reordered, 0);
}

#[test]
fn packet_beyond_the_history_counts_as_lost() {
    let last = HISTORY_LENGTH * 2;
    let report = report_for(&[last, 0], last + 1);
    assert_eq!((report.received, report.lost), (1, last));
}

#[test]
fn nothing_received_is_total_loss() {
    let report = report_for(&[], 10);
    assert_eq!((report.received, report.lost), (0, 10));
}

#[test]
fn jitter_follows_the_rfc_3550_estimate() {
    let mut arrivals = Arrivals::new();
    arrivals.record(0, millis(0), millis(50));
    arrivals.record(1, millis(10), millis(76));
    assert_eq!(arrivals.report(2, 1).unwrap().jitter, millis(1));
    arrivals.record(2, millis(20), millis(86));
    let jitter = arrivals.report(3, 1).unwrap().jitter.as_secs_f64();
    assert!((jitter - 0.000_937_5).abs() < 1e-9);
}

#[test]
fn constant_clock_offset_causes_no_jitter() {
    let mut arrivals = Arrivals::new();
    for sequence in 0..100 {
        let sent_at = millis(sequence);
        arrivals.record(sequence, sent_at, sent_at + Duration::from_secs(3600));
    }
    assert!(arrivals.report(100, 1).unwrap().jitter < Duration::from_nanos(10));
}

#[test]
fn contradicting_packet_count_is_refused() {
    let mut arrivals = Arrivals::new();
    arrivals.record(5, Duration::ZERO, Duration::ZERO);
    assert!(arrivals.report(5, 1).is_none());
}
