use prodrome_json::FromJson;
use serde::Serialize;
use ts_rs::TS;
use viewtree::asks::Kinded;

/// The `A` of a page that asks nothing once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, FromJson, TS)]
pub enum Never {}

impl Kinded for Never {
    fn kind(&self) -> &'static str {
        match *self {}
    }
}
