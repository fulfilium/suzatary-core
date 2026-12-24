//! The day a message says it was written.

use chrono::NaiveDate;
use mail_parser::Message;

/// The day the `Date` header writes, in its own zone, as IMAP's `SENTSINCE` reads it; `None`
/// when the header is missing or unreadable.
pub(crate) fn day(message: &Message<'_>) -> Option<NaiveDate> {
    let date = message.date()?;
    NaiveDate::from_ymd_opt(date.year.into(), date.month.into(), date.day.into())
}
