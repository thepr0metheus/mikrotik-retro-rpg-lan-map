//! Locks whose owner may fail.

use std::sync::{Mutex, MutexGuard, PoisonError};

/// State behind a lock, that a panic in another request does not put out of use. A store keeps what it holds on disk, and a thread that died
/// mid-way left the files as whole as `AtomicFile` keeps them: the state is read on, not given up for lost.
#[derive(Debug, Default)]
pub struct Locked<T> {
    state: Mutex<T>,
}

impl<T> Locked<T> {
    /// `value` behind a lock.
    pub const fn new(value: T) -> Self {
        Self { state: Mutex::new(value) }
    }

    /// The state, for as long as the guard lives.
    pub(crate) fn lock(&self) -> MutexGuard<'_, T> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Does `work` with the state held.
    pub fn with<R>(&self, work: impl FnOnce(&mut T) -> R) -> R {
        work(&mut self.lock())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::thread;

    #[test]
    fn state_goes_on_after_a_panic_under_its_lock() {
        let state = Arc::new(Locked::new(1));
        let other = Arc::clone(&state);
        let died = thread::spawn(move || {
            let _held = other.lock();
            std::panic::panic_any("a request failed");
        })
        .join();
        assert!(died.is_err());
        assert_eq!(state.with(|value| *value), 1);
    }
}
