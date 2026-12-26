//! The live screen. The tests run on a thread of their own, so drawing never delays a
//! measurement.

use std::io::{self, IsTerminal};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::thread;
use std::time::Duration;

use ratatui::DefaultTerminal;
use ratatui::crossterm::event::{self, Event as Input, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

use crate::display::{Display, Event};
use crate::error::{Error, Result};
use state::{State, Update};

mod digits;
mod state;
mod view;

const REDRAW_INTERVAL: Duration = Duration::from_millis(100);

/// Whether somebody can watch the screen and press keys.
pub fn is_available() -> bool {
    // Consoles on Windows can draw a screen and do not set this variable.
    let is_dumb = std::env::var_os("TERM").map_or(cfg!(unix), |name| name == "dumb");
    io::stdout().is_terminal() && io::stdin().is_terminal() && !is_dumb
}

/// Runs `work` behind the screen and returns its result once the terminal is back to normal.
/// When the user stops it, the work is abandoned and ends with the program.
pub fn run<T: Send + 'static>(
    work: impl FnOnce(&mut dyn Display) -> Result<T> + Send + 'static,
) -> Result<T> {
    let (updates, received) = channel();
    let (results, result) = channel();
    let mut terminal = ratatui::try_init().map_err(Error::Output)?;
    let started = thread::Builder::new().spawn(move || {
        let outcome = work(&mut Forwarder { updates });
        // The screen may already have been left.
        let _ = results.send(outcome);
    });
    let watched = started.map_err(Error::Output).and_then(|_| watch(&mut terminal, &received));
    ratatui::try_restore().map_err(Error::Output)?;
    watched?;
    result.recv().unwrap_or(Err(Error::Disconnected))
}

struct Forwarder {
    updates: Sender<Update>,
}

impl Display for Forwarder {
    fn show(&mut self, event: Event) -> Result<()> {
        let update = match event {
            Event::Queued(position) => Update::Queued(position),
            Event::Started { settings, server } => Update::Started { settings, server },
            Event::Progress(progress) => Update::Progress(progress.clone()),
            Event::Finished(_) => Update::Finished,
        };
        self.updates.send(update).map_err(|_| Error::Cancelled)
    }
}

/// Returns when the work is done, which closes the channel, or when the user has enough.
fn watch(terminal: &mut DefaultTerminal, updates: &Receiver<Update>) -> Result<()> {
    let mut state = State::default();
    loop {
        terminal.draw(|frame| view::draw(frame, &state)).map_err(Error::Output)?;
        if wants_to_stop()? {
            return Err(Error::Cancelled);
        }
        match updates.recv_timeout(REDRAW_INTERVAL) {
            Ok(update) => {
                state.apply(update);
                updates.try_iter().for_each(|update| state.apply(update));
            }
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
    }
}

/// Takes all keys that were pressed since the last time.
fn wants_to_stop() -> Result<bool> {
    while event::poll(Duration::ZERO).map_err(Error::Output)? {
        if let Input::Key(key) = event::read().map_err(Error::Output)?
            && is_stop_key(&key)
        {
            return Ok(true);
        }
    }
    Ok(false)
}

fn is_stop_key(key: &KeyEvent) -> bool {
    let is_interrupt = key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL);
    key.kind == KeyEventKind::Press
        && (is_interrupt || matches!(key.code, KeyCode::Char('q' | 'Q') | KeyCode::Esc))
}
