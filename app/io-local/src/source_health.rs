//! Every source's health on disk, as one [`Register`] keyed by [`SourceKey`]. It lives beside
//! the triage heartbeat, box-local and never pushed.
//!
//! [`Register`]: suzatary_health::health::Register

use std::path::{Path, PathBuf};

use suzatary_health::health::SourceKey;

use crate::docs::{DocCodec, Docs, Locked};
use crate::health_file::HealthFile;
use suzatary_store::store::StoreError;

/// The register; absent is a box that has read from nothing yet.
pub type Health = HealthFile<SourceKey>;

/// The register's file name, beside the heartbeat.
pub const FILE: &str = "source-health.json";

/// The register's file beside `heartbeat`.
#[must_use]
pub fn file_beside(heartbeat: &Path) -> PathBuf {
    heartbeat.with_file_name(FILE)
}

/// The register beside `heartbeat`, its lock beside it.
#[must_use]
pub fn beside(heartbeat: &Path) -> Health {
    let path = file_beside(heartbeat);
    let lock = path.with_extension("lock");
    let docs = Docs::new("source health", move |()| path.clone(), &DocCodec::JSON);
    HealthFile::new(docs, lock)
}

/// The print of a source key the box no longer reads: the account's calendars as the old Google
/// reader kept them.
const RETIRED: &str = "google-calendar:";

/// Remove from the register beside `heartbeat` each entry of the retired Google calendar reader,
/// which [`SourceKey`] no longer parses, so the register reads again; answers how many it held.
/// A migration, to run once on each deployment and then delete with this function.
///
/// # Errors
/// The register unreadable or not written.
pub fn drop_retired_calendars(heartbeat: &Path) -> Result<usize, StoreError> {
    let path = file_beside(heartbeat);
    let lock = path.with_extension("lock");
    let docs = Docs::new("source health", move |()| path.clone(), &DocCodec::JSON);
    let raw = Locked::<serde_json::Map<String, serde_json::Value>>::new(docs, lock);
    let mut dropped = 0;
    raw.rewrite(|held| {
        let mut kept = held?.clone();
        kept.retain(|key, _| !key.starts_with(RETIRED));
        dropped = held.map_or(0, |held| held.len() - kept.len());
        (dropped > 0).then_some(kept)
    })?;
    Ok(dropped)
}

#[cfg(test)]
mod tests {
    use suzatary_health::health::Failure;
    use suzatary_health::health::{Healths, Outcome, Reading, Register as _};
    use suzatary_mail::mail::fault::Fault;
    use suzatary_mail::mail::sync_report::{AccountSync, SyncReport};
    use suzatary_testkit::world::mail::account_email as email;

    use super::*;

    fn at(hour: u32) -> chrono::NaiveDateTime {
        chrono::NaiveDate::from_ymd_opt(2026, 10, 1)
            .and_then(|day| day.and_hms_opt(hour, 0, 0))
            .expect("an instant")
    }

    fn report(ok: bool) -> SyncReport {
        SyncReport {
            unheld: None,
            synced: vec![AccountSync {
                account: email("ada"),
                outcome: if ok {
                    suzatary_mail::outcome::Outcome::Succeeded
                } else {
                    suzatary_mail::outcome::Outcome::Failed(Fault::NeedsLogin)
                },
                tail: if ok { "done" } else { "IMAP: not connected" }.to_owned(),
            }],
            notmuch: String::new(),
        }
    }

    #[test]
    fn results_recorded_into_the_file_read_back_as_their_join() {
        let dir = suzatary_testkit::scratch("source-health");
        let store = beside(&dir.path().join("triage-heartbeat"));
        for (ok, hour) in [(true, 1), (false, 2)] {
            store
                .join(&Healths::of_sync(&report(ok), at(hour)))
                .expect("recorded");
        }
        store
            .join(&Healths::one(
                SourceKey::Drive,
                at(3),
                Outcome::Succeeded,
                "",
            ))
            .expect("joined");
        assert!(dir.path().join(FILE).is_file());
        let read = store.healths().expect("readable");
        assert_eq!(
            read.reading(&SourceKey::Mail(email("ada"))),
            Some(Reading::Failing {
                at: at(2),
                class: Failure::NeedsLogin,
                words: "IMAP: not connected".to_owned(),
                since: at(1),
            })
        );
        assert_eq!(
            read.reading(&SourceKey::Drive),
            Some(Reading::Ok { at: at(3) })
        );
    }

    /// Each writer opens its own handle, as each process does.
    #[test]
    fn writers_that_join_at_once_lose_no_result() {
        let dir = suzatary_testkit::scratch("source-health");
        let heartbeat = dir.path().join("triage-heartbeat");
        let writers: Vec<_> = (0..4)
            .map(|writer| {
                let store = beside(&heartbeat);
                std::thread::spawn(move || {
                    for n in 0..25 {
                        let key = SourceKey::Mail(email(&format!("w{writer}n{n}")));
                        store
                            .join(&Healths::one(key, at(1), Outcome::Succeeded, ""))
                            .expect("joined");
                    }
                })
            })
            .collect();
        for writer in writers {
            writer.join().expect("a writer finished");
        }
        let read = beside(&heartbeat).healths().expect("readable");
        assert_eq!(read.readings().count(), 100);
    }
}
