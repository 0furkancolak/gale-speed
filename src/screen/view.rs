//! Draws the state. Holds no state of its own.

use ratatui::Frame;
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::symbols::Marker;
use ratatui::text::Line;
use ratatui::widgets::{Axis, Block, Chart, Dataset, GraphType, Paragraph, Sparkline};

use super::digits::{self, large};
use super::state::{Phase, State};
use crate::format;
use crate::report;
use crate::settings::Direction;

#[cfg(test)]
mod tests;

const PLAIN_ROWS: u16 = 1;
const SPEED_ROWS: u16 = digits::HEIGHT as u16 + 3;
const LATENCY_ROWS: u16 = 5;
/// Room above the highest point of a graph.
const HEADROOM: f64 = 1.1;

pub fn draw(frame: &mut Frame, state: &State) {
    let [heading, speeds, graphs, latency, help] = Layout::vertical([
        Constraint::Length(PLAIN_ROWS),
        Constraint::Length(SPEED_ROWS),
        Constraint::Min(0),
        Constraint::Length(LATENCY_ROWS),
        Constraint::Length(PLAIN_ROWS),
    ])
    .areas(frame.area());
    frame.render_widget(Paragraph::new(heading_text(state)).style(Modifier::BOLD), heading);
    draw_lanes(frame, speeds, |frame, area, direction| draw_speed(frame, area, state, direction));
    draw_lanes(frame, graphs, |frame, area, direction| draw_graph(frame, area, state, direction));
    draw_latency(frame, latency, state);
    frame.render_widget(Paragraph::new("q, Esc or Ctrl-C: stop"), help);
}

fn heading_text(state: &State) -> String {
    match (state.phase, &state.test) {
        (Phase::Queued(position), _) => report::queue_line(position),
        (Phase::Connecting, _) | (_, None) => "Connecting".to_owned(),
        (Phase::Running, Some((settings, server))) => report::heading(settings, *server),
        (Phase::Finished, Some(_)) => "Finished".to_owned(),
    }
}

fn draw_lanes(frame: &mut Frame, area: Rect, mut draw: impl FnMut(&mut Frame, Rect, Direction)) {
    let [left, right] = Layout::horizontal([Constraint::Fill(1), Constraint::Fill(1)]).areas(area);
    draw(frame, left, Direction::Download);
    draw(frame, right, Direction::Upload);
}

fn color(direction: Direction) -> Color {
    match direction {
        Direction::Upload => Color::Magenta,
        Direction::Download => Color::Cyan,
    }
}

fn draw_speed(frame: &mut Frame, area: Rect, state: &State, direction: Direction) {
    let speed = state.lane(direction).speed_bps.map(format::rate);
    let (number, unit) = speed.as_deref().and_then(|speed| speed.split_once(' ')).unwrap_or(("-", ""));
    let mut lines: Vec<Line> = large(number).into_iter().map(Line::from).collect();
    lines.push(Line::from(unit.to_owned()));
    let text = Paragraph::new(lines).alignment(Alignment::Center).style(color(direction));
    frame.render_widget(text.block(Block::bordered().title(report::title(direction))), area);
}

fn draw_graph(frame: &mut Frame, area: Rect, state: &State, direction: Direction) {
    let history = &state.lane(direction).history;
    if history.is_empty() {
        // Axes without a measurement would show made-up values.
        return frame.render_widget(Block::bordered(), area);
    }
    let highest = history.iter().map(|(_, speed)| *speed).fold(1.0, f64::max) * HEADROOM;
    let seconds = history.last().map_or(1.0, |(second, _)| second.max(1.0));
    let data = Dataset::default()
        .marker(Marker::Braille)
        .graph_type(GraphType::Line)
        .style(color(direction))
        .data(history);
    let speeds = Axis::default().bounds([0.0, highest]).labels(["0".to_owned(), format::rate(highest)]);
    let times = Axis::default().bounds([0.0, seconds]).labels(["0 s".to_owned(), format!("{seconds:.0} s")]);
    frame.render_widget(Chart::new(vec![data]).block(Block::bordered()).x_axis(times).y_axis(speeds), area);
}

fn draw_latency(frame: &mut Frame, area: Rect, state: &State) {
    let title = match state.last_round_trip {
        Some(time) => format!("Latency under load: {:.2} ms", report::millis(time)),
        None => "Latency under load".to_owned(),
    };
    let block = Block::bordered().title(title);
    let width = usize::from(block.inner(area).width);
    let newest = &state.round_trips[state.round_trips.len().saturating_sub(width)..];
    let style = Style::default().fg(Color::Yellow);
    frame.render_widget(Sparkline::default().data(newest).style(style).block(block), area);
}
