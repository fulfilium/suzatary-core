//! The calendar: what a `source` plugin learned of the owner's calendars, read from its store.
//!
//! A CACHE-tier store: box-local, never pushed, rebuilt by syncing again. Its schema is the
//! reading schema the plugin contract publishes (`app/wit/schemas/calendar.schema`): one
//! `Learned` event per occurrence, keyed by its calendar, its original start and its `UID`; two
//! hosts syncing at once are a conflict shown whole.
//!
//! Meetings are never todos: nothing here writes to a chain, and a reader marks every title as
//! other people's words, as mail is.

mod attendees;
pub(crate) mod bounds;
mod content;
pub mod effect;
mod event;
mod kept;
mod listing;
mod name;
mod occurrence;
pub mod page;
mod point;
mod provider;
mod readback;
mod reading;
mod when;

pub use attendees::{Attendees, MAX_ATTENDEES};
pub use bounds::{CALENDARS, EVENTS, MAX_ANSWER, Unread, window};
pub(crate) use content::NotAnOccurrence;
pub use content::{Content, MAX_TEXT, Status};
pub use event::{EventTitle, NewEvent, SINK_SCHEMA};
pub use kept::{Kept, learn_kept};
pub use listing::{Calendars, Listed};
pub use name::{CalendarName, OccurrenceId, account_folder};
pub use occurrence::{Occurrence, Said};
pub use point::Point;
pub use provider::Provider;
pub use readback::{Read, ReadBack, Sent};
pub use reading::{Calendar, Day, Entry};
pub use suzatary_address::{AttendeeName, MAX_NAME, NotAName};
pub use when::When;

/// The calendar's reading schema, published with the plugin contract: a store whose schema has
/// its registers is a calendar, and a source that writes them is read as one.
pub const SCHEMA: &str = include_str!("../../wit/schemas/calendar.schema");
