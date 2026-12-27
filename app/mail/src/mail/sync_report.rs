//! What one mail sync came to, account by account.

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
    /// When it began: what reached an account later may be in no index yet.
    pub began: Instant,
    /// Every account, in the roster's order.
    pub synced: Vec<AccountSync>,
    /// What `notmuch new` came to.
    pub indexed: Outcome<()>,
    /// The last line `notmuch new` printed.
    pub notmuch: String,
    /// Why the sync ran without its hold, `None` when it took it: a removed account's mail
    /// deleted meanwhile may have been pulled back.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unheld: Option<String>,
}

impl SyncReport {
    /// Whether the index holds every message the folders `account` syncs held at `moment`.
    #[must_use]
    pub fn read_after(&self, account: &AccountEmail, moment: Instant) -> bool {
        self.began > moment
            && self.indexed == Outcome::Succeeded
            && self
                .synced
                .iter()
                .any(|row| row.account == *account && row.outcome == Outcome::Succeeded)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sync_report_carries_the_fields_its_readers_name() {
        let report = SyncReport {
            began: chrono::DateTime::UNIX_EPOCH.naive_utc(),
            unheld: None,
            synced: vec![AccountSync {
                account: crate::mail::account_email::AccountEmail::new("her@example.test")
                    .expect("an address"),
                outcome: crate::outcome::Outcome::Failed(crate::mail::fault::Fault::Unclassified),
                tail: "connection refused".to_owned(),
            }],
            indexed: Outcome::Succeeded,
            notmuch: "No new mail.".to_owned(),
        };
        assert_eq!(
            serde_json::to_string(&report).expect("serialises"),
            r#"{"began":"1970-01-01T00:00:00","synced":[{"account":"her@example.test","outcome":{"failed":{"kind":"unclassified"}},"tail":"connection refused"}],"indexed":"succeeded","notmuch":"No new mail."}"#
        );
    }
}
