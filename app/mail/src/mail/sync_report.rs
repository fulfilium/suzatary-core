//! What one mail sync came to, account by account.

use std::collections::BTreeMap;

use prodrome_data::instant::Instant;
use serde::{Deserialize, Serialize};

use super::account_email::AccountEmail;
use crate::outcome::Outcome;

/// One account's sync outcome. A failure is an outcome, never a stop: one
/// expired token must not cost the other accounts their sync.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountSync {
    pub account: crate::mail::account_email::AccountEmail,
    pub outcome: crate::outcome::Outcome<super::fault::Fault>,
    /// The last line of what it said.
    pub tail: String,
}

/// Persisted at the last-sync path, where `suzatary gate` and `sync_mail` read it back, so a
/// renamed field is renamed for both.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncReport {
    /// When the last sync that brought all of the account's mail, and that the index took, began:
    /// this one or an earlier one. An account no such sync has read is not in it.
    pub read: BTreeMap<AccountEmail, Instant>,
    /// Every account, in the roster's order.
    pub synced: Vec<AccountSync>,
    /// The last line `notmuch new` printed.
    pub notmuch: String,
    /// Why the sync ran without its hold, `None` when it took it: a removed account's mail
    /// deleted meanwhile may have been pulled back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unheld: Option<String>,
}

/// How much of an account's mail one sync brought.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reach {
    /// Everything its folders held when the sync began.
    Whole,
    /// It failed, or its folders may hold more.
    Part,
}

/// `before` after a sync that began at `began` and brought each account's `reached`, which the
/// index took or not.
#[must_use]
pub fn readings(
    before: &BTreeMap<AccountEmail, Instant>,
    began: Instant,
    reached: impl IntoIterator<Item = (AccountEmail, Reach)>,
    indexed: &Outcome<()>,
) -> BTreeMap<AccountEmail, Instant> {
    reached
        .into_iter()
        .filter_map(|(account, reach)| {
            let read = match (reach, indexed) {
                (Reach::Whole, Outcome::Succeeded) => began,
                (Reach::Part, _) | (_, Outcome::Failed(())) => *before.get(&account)?,
            };
            Some((account, read))
        })
        .collect()
}

impl SyncReport {
    /// Whether the index holds every message the folders `account` syncs held at `moment`, as far
    /// back as a sync asks. A plugin answers a window at a time, so its account says so only from a
    /// sync that brought nothing new. A reading dated after `now` was dated by a clock that was
    /// fast, so it says nothing.
    #[must_use]
    pub fn read_after(&self, account: &AccountEmail, moment: Instant, now: Instant) -> bool {
        self.read
            .get(account)
            .is_some_and(|began| moment < *began && *began <= now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_partial_sync_or_a_failed_index_keeps_the_reading_before_it() {
        let ada = AccountEmail::new("ada@example.test").expect("an address");
        let at = |seconds| {
            chrono::DateTime::UNIX_EPOCH.naive_utc() + std::time::Duration::from_secs(seconds)
        };
        let row = |reach| [(ada.clone(), reach)];
        let first = readings(
            &BTreeMap::new(),
            at(1),
            row(Reach::Whole),
            &Outcome::Succeeded,
        );
        assert_eq!(first, BTreeMap::from([(ada.clone(), at(1))]));
        for (reach, indexed) in [
            (Reach::Part, Outcome::Succeeded),
            (Reach::Whole, Outcome::Failed(())),
        ] {
            assert_eq!(readings(&first, at(2), row(reach), &indexed), first);
        }
        assert_eq!(
            readings(&first, at(2), [], &Outcome::Succeeded),
            BTreeMap::new()
        );
    }

    #[test]
    fn a_sync_report_carries_the_fields_its_readers_name() {
        let report = SyncReport {
            read: BTreeMap::new(),
            unheld: None,
            synced: vec![AccountSync {
                account: crate::mail::account_email::AccountEmail::new("her@example.test")
                    .expect("an address"),
                outcome: crate::outcome::Outcome::Failed(crate::mail::fault::Fault::Unclassified),
                tail: "connection refused".to_owned(),
            }],
            notmuch: "No new mail.".to_owned(),
        };
        assert_eq!(
            serde_json::to_string(&report).expect("serialises"),
            r#"{"read":{},"synced":[{"account":"her@example.test","outcome":{"failed":{"kind":"unclassified"}},"tail":"connection refused"}],"notmuch":"No new mail."}"#
        );
    }
}
