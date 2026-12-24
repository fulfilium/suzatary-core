//! What a read-only IMAP session is asked: the inbox's name, a search's [`Criteria`], and the day
//! the routine pull starts from.

mod criteria;

pub use criteria::{Criteria, Key, Quoted};

/// What an `EXAMINE` answered that a reader needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selected {
    /// The generation the folder's UIDs are relative to.
    pub uidvalidity: String,
}

/// The server name of the inbox, which RFC 3501 makes case-insensitive.
pub const INBOX: &str = "INBOX";

/// How far back the routine INBOX pull reaches, in days: the corpus limit.
pub(crate) const SYNC_WINDOW_DAYS: u64 = 7;

#[must_use]
pub fn window_start(today: chrono::NaiveDate) -> chrono::NaiveDate {
    today
        .checked_sub_days(chrono::Days::new(SYNC_WINDOW_DAYS))
        .unwrap_or(chrono::NaiveDate::MIN)
}
