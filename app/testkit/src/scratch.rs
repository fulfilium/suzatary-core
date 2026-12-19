//! A test's scratch directories. Each goes when its test ends, a failed test's too, unless
//! `SUZATARY_KEEP_SCRATCH` is set; each names itself in the test's output, which a failure shows.

use std::any::Any;
use std::cell::RefCell;
use std::path::PathBuf;

use tempfile::TempDir;

const KEEP: &str = "SUZATARY_KEEP_SCRATCH";

/// A fresh directory named after `name`, removed when the value drops.
///
/// # Panics
///
/// When the system's temporary directory cannot be written.
#[must_use]
pub fn scratch(name: &str) -> TempDir {
    let keep = kept();
    let dir = tempfile::Builder::new()
        .prefix(&format!("suzatary-{name}-"))
        .disable_cleanup(keep)
        .tempdir()
        .expect("a scratch directory");
    let fate = if keep {
        format!("kept ({KEEP} is set)")
    } else {
        format!("removed when the test ends; {KEEP}=1 keeps it")
    };
    eprintln!("scratch {}: {fate}", dir.path().display());
    dir
}

/// The running test's own directory, removed when the test's thread ends (libtest runs each test
/// on its own): the place for a path that a value outliving the test holds, as a test server
/// holds its fakes for the process. A thread the test spawns has a directory of its own.
#[must_use]
pub fn this_test() -> PathBuf {
    DIR.with(|dir| dir.path.path().to_path_buf())
}

/// `value` is dropped when the running test's thread ends, before the directory goes: a test
/// server's runtime, whose drop stops its tasks and waits for a running blocking round.
pub fn held_until_test_ends(value: Box<dyn Any>) {
    DIR.with(|dir| dir.held.borrow_mut().push(value));
}

thread_local! {
    static DIR: ThisTest = ThisTest {
        held: RefCell::new(Vec::new()),
        path: scratch("test"),
    };
}

fn kept() -> bool {
    std::env::var_os(KEEP).is_some()
}

struct ThisTest {
    held: RefCell<Vec<Box<dyn Any>>>,
    path: TempDir,
}

/// Drops what the test holds, then removes the directory. A server holds nothing left running by
/// then, so nothing writes into the directory again.
impl Drop for ThisTest {
    fn drop(&mut self) {
        self.held.get_mut().clear();
    }
}
