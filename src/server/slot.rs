use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::time::Duration;

#[cfg(test)]
mod tests;

/// A counting semaphore whose permits return on drop, even when a session panics.
pub struct Slots {
    free: Mutex<usize>,
    released: Condvar,
}

pub struct SlotGuard(Arc<Slots>);

impl Slots {
    pub fn new(count: usize) -> Self {
        Self { free: Mutex::new(count), released: Condvar::new() }
    }

    pub fn acquire(slots: &Arc<Self>, patience: Duration) -> Option<SlotGuard> {
        let free = slots.free.lock().unwrap_or_else(PoisonError::into_inner);
        let (mut free, _) = slots
            .released
            .wait_timeout_while(free, patience, |free| *free == 0)
            .unwrap_or_else(PoisonError::into_inner);
        if *free == 0 {
            return None;
        }
        *free -= 1;
        Some(SlotGuard(Arc::clone(slots)))
    }
}

impl Drop for SlotGuard {
    fn drop(&mut self) {
        let mut free = self.0.free.lock().unwrap_or_else(PoisonError::into_inner);
        *free += 1;
        self.0.released.notify_one();
    }
}
