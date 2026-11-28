//! A program that owns the address: the one that holds the whole window.

use crate::program::Program;

/// An element that also owns the address. The host sends `url_changed` for every change of the
/// address, the application's own `Navigate` included, and `url_requested` for every link
/// followed and every open asked inside its root; a request moves the address only through the
/// `Navigate` the application answers. Its effects are navigation alone, so no element can write
/// the address.
pub trait Application: Program<Effect = Navigate<Self::Url>> {
    type Url: Clone + PartialEq;
    /// Where a request came from, in the application's own terms.
    type Origin;
    fn url_changed(url: Self::Url) -> Self::Msg;
    fn url_requested(request: Requested<Self::Url, Self::Origin>) -> Self::Msg;
}

/// A move of the address: a new entry of the history, or the entry the reader is at.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(
    feature = "host",
    derive(serde::Serialize, serde::Deserialize, ts_rs::TS)
)]
#[cfg_attr(feature = "host", serde(tag = "type"))]
pub enum Navigate<U> {
    Push { url: U },
    Replace { url: U },
}

impl<U> Navigate<U> {
    /// The same entry, to another address.
    #[must_use]
    pub fn map<V>(self, f: impl FnOnce(U) -> V) -> Navigate<V> {
        match self {
            Navigate::Push { url } => Navigate::Push { url: f(url) },
            Navigate::Replace { url } => Navigate::Replace { url: f(url) },
        }
    }
}

/// A part of the application asked for `to`: the address it names, as the entry it asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
#[cfg_attr(feature = "host", derive(serde::Deserialize, ts_rs::TS))]
pub struct Requested<U, O> {
    pub from: O,
    pub to: Navigate<U>,
}
