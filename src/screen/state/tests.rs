use super::*;
use crate::settings::{TcpSettings, Traffic, Transport};

fn started(direction: Direction) -> Update {
    let settings = TestSettings {
        transport: Transport::Tcp(TcpSettings::default()),
        traffic: Traffic::OneWay(direction),
        duration_secs: 1,
        omit_secs: 0,
        parallel: 1,
    };
    Update::Started { settings, server: ([127, 0, 0, 1], 1).into() }
}

/// A quarter of a second with this many bytes.
fn sample(direction: Direction, bytes: u64) -> Update {
    let (from, to) = (Duration::from_millis(250), Duration::from_millis(500));
    Update::Progress(Progress::Sample(Interval { direction, from, to, bytes, is_omitted: false }))
}

#[test]
fn speed_is_smoothed_and_the_graph_is_not() {
    let mut state = State::default();
    state.apply(started(Direction::Upload));
    state.apply(sample(Direction::Upload, 1000));
    assert_eq!(state.upload.speed_bps, Some(32_000.0));
    state.apply(sample(Direction::Upload, 2000));
    assert_eq!(state.upload.speed_bps, Some(48_000.0));
    assert_eq!(state.upload.history, [(0.5, 32_000.0), (0.5, 64_000.0)]);
}

#[test]
fn the_next_test_keeps_the_other_direction() {
    let mut state = State::default();
    state.apply(started(Direction::Upload));
    state.apply(sample(Direction::Upload, 1000));
    state.apply(Update::Progress(Progress::RoundTrip(Duration::from_millis(2))));
    state.apply(Update::Finished);
    state.apply(started(Direction::Download));
    assert!(state.upload.speed_bps.is_some());
    assert!(state.round_trips.is_empty());
    assert_eq!(state.phase, Phase::Running);
}
