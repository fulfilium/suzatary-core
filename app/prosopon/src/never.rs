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

/// An application with no effects of its own has no asks in them to map.
impl<A, B> crate::effect::Asks<A, B> for Never {
    type Mapped = Never;

    fn map(self, _: &mut impl FnMut(A) -> B) -> Never {
        match self {}
    }
}
