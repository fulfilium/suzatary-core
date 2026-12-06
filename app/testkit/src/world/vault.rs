//! The owner's Drive vault that keeps what it is given and answers where it put it.

use std::sync::Mutex;

use suzatary_base::drive_path::{DriveFailure, DrivePath};
use suzatary_held::vault::{self, Vault};

/// Every file kept, as `(name, bytes)` in the order kept.
#[derive(Default)]
pub struct FakeVault(pub Mutex<Vec<(String, Vec<u8>)>>);

impl Vault for FakeVault {
    fn keep(&self, name: &str, bytes: &[u8]) -> Result<DrivePath, DriveFailure> {
        self.0
            .lock()
            .expect("unpoisoned")
            .push((name.to_owned(), bytes.to_vec()));
        vault::folder()
            .join(name)
            .map_err(|failed| DriveFailure::Refused(failed.to_string()))
    }
}
