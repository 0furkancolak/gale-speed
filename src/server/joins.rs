use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use super::slot::SlotGuard;
use crate::connection::{Control, POLL_INTERVAL};
use crate::error::{Error, Result};
use crate::settings::TestSettings;
use crate::tcp::DataStream;

#[cfg(test)]
mod tests;

/// Restarts with every stream that joins, so many streams over a slow line are no problem.
const JOIN_LIMIT: Duration = Duration::from_secs(5);

/// Hands data streams, which arrive on connections of their own, to the running test.
#[derive(Default)]
pub struct JoinDesk {
    waiting_test: Mutex<Option<WaitingTest>>,
}

struct WaitingTest {
    token: u64,
    streams: Sender<Joined>,
}

/// The slot keeps the stream counted as an open connection.
pub struct Joined {
    pub data: DataStream,
    pub slot: SlotGuard,
}

/// Ends the waiting on drop.
pub struct Booking {
    desk: Arc<JoinDesk>,
    streams: Receiver<Joined>,
}

impl JoinDesk {
    pub fn book(desk: &Arc<Self>, token: u64) -> Booking {
        let (sender, streams) = channel();
        *desk.lock() = Some(WaitingTest { token, streams: sender });
        Booking { desk: Arc::clone(desk), streams }
    }

    /// Returns `false` when no test waits for streams with this token.
    pub fn deliver(&self, token: u64, joined: Joined) -> bool {
        match self.lock().as_ref() {
            Some(test) if test.token == token => test.streams.send(joined).is_ok(),
            _ => false,
        }
    }

    fn lock(&self) -> MutexGuard<'_, Option<WaitingTest>> {
        self.waiting_test.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Booking {
    fn drop(&mut self) {
        *self.desk.lock() = None;
    }
}

impl Booking {
    /// Waits until every expected stream has joined exactly once.
    pub fn collect(&self, control: &mut Control, settings: &TestSettings) -> Result<Vec<Joined>> {
        let expected = settings.traffic.directions().len() * usize::from(settings.parallel);
        let mut joined: Vec<Joined> = Vec::new();
        let mut deadline = Instant::now() + JOIN_LIMIT;
        while joined.len() < expected {
            match self.streams.recv_timeout(POLL_INTERVAL) {
                Ok(new) if is_expected(&new.data, settings, &joined) => {
                    joined.push(new);
                    deadline = Instant::now() + JOIN_LIMIT;
                }
                Ok(_) => return Err(Error::InvalidMessage("unexpected data stream")),
                Err(RecvTimeoutError::Timeout) => control.expect_silence()?,
                Err(RecvTimeoutError::Disconnected) => return Err(Error::Disconnected),
            }
            if Instant::now() >= deadline {
                return Err(Error::Timeout("waiting for the client's data streams"));
            }
        }
        Ok(joined)
    }
}

fn is_expected(new: &DataStream, settings: &TestSettings, joined: &[Joined]) -> bool {
    let is_duplicate =
        joined.iter().any(|known| (known.data.direction, known.data.index) == (new.direction, new.index));
    settings.traffic.includes(new.direction) && new.index < settings.parallel && !is_duplicate
}
