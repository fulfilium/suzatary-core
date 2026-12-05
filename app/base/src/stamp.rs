//! An instant on the box's clock as the wire prints it, which a type that derives `FromJson`
//! holds in place of chrono's `NaiveDateTime`, a type this crate cannot give a read.

use chrono::NaiveDateTime;
use prodrome_json::{At, FromJson, Problem, Refused};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Stamp(pub NaiveDateTime);

impl FromJson for Stamp {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        at.str()?
            .parse()
            .map(Stamp)
            .map_err(|why: chrono::ParseError| Refused::new(Problem::Message(why.to_string())))
    }
}
