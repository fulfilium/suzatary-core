use std::sync::{Condvar, Mutex, MutexGuard, PoisonError};
use std::thread::ThreadId;

use super::{StoreError, WriteLock};

/// What serialises a prodrome's writers above the database's own lock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hold {
    /// This process's threads, reentrant: a batch holds it while each write inside takes its own.
    Reentrant,
    /// An `flock` on this file, opened afresh for each hold; never taken twice by one thread.
    File(&'static str),
}

/// A [`Hold`] between this process's threads alone. Under [`Hold::File`] a second take by the
/// thread that owns it is refused, where the box's `flock` would hang.
#[derive(Debug)]
pub struct Threads {
    hold: Hold,
    owner: Mutex<Option<Owner>>,
    released: Condvar,
}

#[derive(Debug)]
struct Owner {
    thread: ThreadId,
    /// How many of its takes have still to be let go, besides the first.
    deeper: u32,
}

impl Threads {
    #[must_use]
    pub const fn of(hold: Hold) -> Self {
        Self {
            hold,
            owner: Mutex::new(None),
            released: Condvar::new(),
        }
    }

    /// # Errors
    /// [`StoreError`] when this thread already owns it and the hold is a file's.
    pub fn hold(&self, store: &'static str) -> Result<Box<dyn WriteLock + '_>, StoreError> {
        let thread = std::thread::current().id();
        let mut owner = self
            .released
            .wait_while(self.owner(), |owner| {
                owner.as_ref().is_some_and(|by| by.thread != thread)
            })
            .unwrap_or_else(PoisonError::into_inner);
        match (owner.as_mut(), self.hold) {
            (None, _) => *owner = Some(Owner { thread, deeper: 0 }),
            (Some(by), Hold::Reentrant) => by.deeper += 1,
            (Some(_), Hold::File(_)) => {
                return Err(StoreError::not_appended(
                    store,
                    "this thread already holds the store's lock; on the box that is a file lock \
                     one process cannot take twice, so this would never return",
                ));
            }
        }
        Ok(Box::new(Taken(self)))
    }

    fn owner(&self) -> MutexGuard<'_, Option<Owner>> {
        self.owner.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// One take of a [`Threads`], let go when dropped.
struct Taken<'a>(&'a Threads);

impl WriteLock for Taken<'_> {}

impl Drop for Taken<'_> {
    fn drop(&mut self) {
        let mut owner = self.0.owner();
        match owner.as_mut() {
            Some(by) if by.deeper > 0 => by.deeper -= 1,
            Some(_) | None => {
                *owner = None;
                self.0.released.notify_one();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicBool, Ordering};

    use super::*;

    #[test]
    fn a_second_take_by_its_owner_is_counted_or_refused() {
        let file = Threads::of(Hold::File("inbox.lock"));
        let first = file.hold("inbox").expect("free");
        assert!(file.hold("inbox").is_err());
        drop(first);
        file.hold("inbox").expect("free again");

        let reentrant = Threads::of(Hold::Reentrant);
        let _outer = reentrant.hold("chain").expect("free");
        let _inner = reentrant.hold("chain").expect("counted");
    }

    #[test]
    fn another_thread_waits_for_the_last_take_to_be_let_go() {
        let hold = Threads::of(Hold::Reentrant);
        let released = AtomicBool::new(false);
        let outer = hold.hold("chain").expect("free");
        let inner = hold.hold("chain").expect("counted");
        std::thread::scope(|threads| {
            threads.spawn(|| {
                let _after = hold.hold("chain").expect("after the first");
                assert!(released.load(Ordering::SeqCst));
            });
            drop(inner);
            std::thread::sleep(std::time::Duration::from_millis(20));
            released.store(true, Ordering::SeqCst);
            drop(outer);
        });
    }
}
