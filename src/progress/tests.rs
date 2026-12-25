use super::*;
use crate::flow::Side;
use crate::settings::{TcpSettings, TestSettings, Traffic, Transport};

/// Runs a flow of two seconds and moves 125 bytes before each of the given moments.
fn intervals_after_ticks(omit_secs: u8, ticks_millis: &[u64]) -> Vec<Interval> {
    let settings = TestSettings {
        transport: Transport::Tcp(TcpSettings::default()),
        traffic: Traffic::OneWay(Direction::Upload),
        duration_secs: 2 - u16::from(omit_secs),
        omit_secs,
        parallel: 1,
    };
    let flow = Flow::new(Direction::Upload, Side::Client, &settings);
    let start = flow.start();
    let mut tracker = IntervalTracker::new(REPORT_STEP);
    ticks_millis
        .iter()
        .filter_map(|&tick| {
            flow.add_bytes(125);
            tracker.poll(&flow, start + Duration::from_millis(tick))
        })
        .collect()
}

#[test]
fn returns_one_interval_per_elapsed_second() {
    let intervals = intervals_after_ticks(0, &[900, 1000, 2000]);
    assert_eq!(intervals.len(), 2);
    assert_eq!((intervals[0].from, intervals[0].to), (Duration::ZERO, Duration::from_secs(1)));
    assert_eq!((intervals[1].from, intervals[1].to), (Duration::from_secs(1), Duration::from_secs(2)));
    assert_eq!((intervals[0].bytes, intervals[1].bytes), (250, 125));
}

#[test]
fn delayed_tick_does_not_shift_the_next_interval() {
    let intervals = intervals_after_ticks(0, &[1050, 1990, 2000]);
    assert_eq!(intervals.len(), 2);
    assert_eq!(intervals[1].from, Duration::from_millis(1050));
    assert_eq!(intervals[1].bytes, 250);
}

#[test]
fn last_interval_may_be_shorter() {
    let intervals = intervals_after_ticks(0, &[1500, 2000]);
    assert_eq!((intervals[1].from, intervals[1].to), (Duration::from_millis(1500), Duration::from_secs(2)));
}

#[test]
fn tiny_leftover_gets_no_interval() {
    assert_eq!(intervals_after_ticks(0, &[1900, 2000]).len(), 1);
}

#[test]
fn nothing_is_returned_after_the_test_duration() {
    assert_eq!(intervals_after_ticks(0, &[1000, 2000, 3000, 4000]).len(), 2);
}

#[test]
fn late_tick_does_not_stretch_the_last_interval() {
    assert_eq!(intervals_after_ticks(0, &[1000, 2090])[1].to, Duration::from_secs(2));
}

#[test]
fn omitted_seconds_are_marked() {
    let intervals = intervals_after_ticks(1, &[1010, 2000]);
    assert_eq!((intervals[0].is_omitted, intervals[1].is_omitted), (true, false));
}

#[test]
fn a_flow_that_ends_early_gets_a_shorter_last_interval() {
    let settings = TestSettings {
        transport: Transport::Tcp(TcpSettings { amount_bytes: Some(1), ..TcpSettings::default() }),
        traffic: Traffic::OneWay(Direction::Upload),
        duration_secs: 300,
        omit_secs: 0,
        parallel: 1,
    };
    let flow = Flow::new(Direction::Upload, Side::Client, &settings);
    let start = flow.start();
    let mut tracker = IntervalTracker::new(REPORT_STEP);
    assert!(tracker.poll(&flow, start + Duration::from_secs(1)).is_some());
    flow.finish_stream();
    let later = start + Duration::from_secs(9);
    assert!(tracker.poll(&flow, later).is_none(), "ended before the previous poll");
    assert!(tracker.poll(&flow, later).is_none());
}
