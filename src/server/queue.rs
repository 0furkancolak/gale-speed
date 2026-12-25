//! Lets one test run at a time and the other clients wait in the order they came.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

#[cfg(test)]
mod tests;

#[derive(Default)]
pub struct TestQueue {
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    is_busy: bool,
    waiting: VecDeque<u64>,
    next_ticket: u64,
}

/// A place in the queue, given up on drop.
pub struct Ticket {
    queue: Arc<TestQueue>,
    number: u64,
}

/// The right to run a test. The next client gets it on drop, even when a session panics.
pub struct Turn {
    queue: Arc<TestQueue>,
}

impl TestQueue {
    /// Returns `None` when `capacity` clients are waiting already.
    pub fn join(queue: &Arc<Self>, capacity: usize) -> Option<Ticket> {
        let mut state = queue.lock();
        if state.waiting.len() >= capacity {
            return None;
        }
        let number = state.next_ticket;
        state.next_ticket += 1;
        state.waiting.push_back(number);
        Some(Ticket { queue: Arc::clone(queue), number })
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Ticket {
    pub fn take_turn(&self) -> Option<Turn> {
        let mut state = self.queue.lock();
        if state.is_busy || state.waiting.front() != Some(&self.number) {
            return None;
        }
        state.is_busy = true;
        state.waiting.pop_front();
        Some(Turn { queue: Arc::clone(&self.queue) })
    }

    /// Counts from one, which is the next to run.
    pub fn position(&self) -> u64 {
        let state = self.queue.lock();
        state
            .waiting
            .iter()
            .zip(1..)
            .find(|(number, _)| **number == self.number)
            .map_or(1, |(_, place)| place)
    }
}

impl Drop for Ticket {
    fn drop(&mut self) {
        self.queue.lock().waiting.retain(|number| *number != self.number);
    }
}

impl Drop for Turn {
    fn drop(&mut self) {
        self.queue.lock().is_busy = false;
    }
}
