//! Reading an account's Junk folder, read-only by construction: no method moves, flags or
//! deletes, and the folder is opened with `EXAMINE` or asked of a plugin, which can only read.

use chrono::NaiveDate;

use crate::mail::junk::{ChurnList, JunkHeader, JunkId, JunkMessage};
use suzatary_mail::mail::oauth::NeedsLogin;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum JunkFailure {
    /// Only a person can fix it.
    #[error("{0}")]
    NeedsLogin(NeedsLogin),
    #[error("{0} is not an account whose Junk this box reads")]
    Unknown(String),
    #[error("{0} has no Junk folder: nothing is marked \\Junk and nothing is named Junk")]
    NoJunkFolder(String),
    #[error("{account}'s Junk holds no message {id}")]
    Missing {
        account: String,
        /// The handle asked for.
        id: JunkId,
    },
    #[error("{account}'s Junk could not be read: {why}")]
    Unreachable {
        account: String,
        /// The server's own words.
        why: String,
    },
}

/// The Junk folders, as the secretary may read them.
pub trait Junk: Sync {
    /// In the roster's order.
    fn junk_accounts(&self) -> Vec<String>;

    fn churn(&self) -> ChurnList;

    /// Every message that arrived on or after `since`, in the order the folder received them,
    /// oldest first.
    fn junk_headers(&self, account: &str, since: NaiveDate)
    -> Result<Vec<JunkHeader>, JunkFailure>;

    fn junk_message(&self, account: &str, id: JunkId) -> Result<JunkMessage, JunkFailure>;
}
