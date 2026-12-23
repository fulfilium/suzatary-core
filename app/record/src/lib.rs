//! What one todo record is: its kinds, its fields and the two source languages of its markup.

#![forbid(unsafe_code)]

pub mod context;
pub mod decoration;
pub mod entries;
pub mod level;
pub mod moves;
pub mod record;
pub mod role;
pub mod todo;
pub mod wire {
    //! The web's payloads of a record.
    pub mod record;
    mod work;

    pub use work::{Does, Work};
}
