use std::time::Duration;

use ratatui::Terminal;
use ratatui::backend::TestBackend;

use super::super::state::Update;
use super::*;
use crate::progress::{Interval, Progress};
use crate::settings::{TcpSettings, TestSettings, Traffic, Transport};

fn drawn(state: &State, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|frame| draw(frame, state)).unwrap();
    terminal.backend().to_string()
}

fn running_state() -> State {
    let settings = TestSettings {
        transport: Transport::Tcp(TcpSettings::default()),
        traffic: Traffic::BothWays,
        duration_secs: 10,
        omit_secs: 0,
        parallel: 1,
    };
    let mut state = State::default();
    state.apply(Update::Started { settings, server: ([127, 0, 0, 1], 5210).into() });
    for second in 1..=3 {
        let (from, to) = (Duration::from_secs(second - 1), Duration::from_secs(second));
        let direction = Direction::Download;
        let sample = Interval { direction, from, to, bytes: 12_500_000, is_omitted: false };
        state.apply(Update::Progress(Progress::Sample(sample)));
    }
    state.apply(Update::Progress(Progress::RoundTrip(Duration::from_micros(1500))));
    state
}

#[test]
fn shows_the_speed_large_with_its_unit_and_the_latency() {
    let screen = drawn(&running_state(), 100, 30);
    for row in large("100.00") {
        assert!(screen.contains(row.trim_end()), "{screen}");
    }
    for text in ["Download", "Upload", "Mbit/s", "127.0.0.1:5210", "Latency under load: 1.50 ms", "3 s"] {
        assert!(screen.contains(text), "{text} is missing:\n{screen}");
    }
}

#[test]
fn shows_the_place_in_the_queue() {
    let mut state = State::default();
    assert!(drawn(&state, 100, 30).contains("Connecting"));
    state.apply(Update::Queued(2));
    assert!(drawn(&state, 100, 30).contains("place 2"));
}

#[test]
fn survives_tiny_terminals() {
    for (width, height) in [(1, 1), (5, 3), (20, 10), (300, 100)] {
        drawn(&running_state(), width, height);
    }
}

#[test]
fn a_direction_without_data_has_no_scale() {
    let screen = drawn(&running_state(), 100, 30);
    assert_eq!(screen.matches(" 0 s ").count(), 1, "{screen}");
    assert!(!screen.contains(" bit/s"), "{screen}");
}
