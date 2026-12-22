use serde::Serialize;
use ts_rs::TS;

use super::{By, Fold, Freshness, Now, Reader};
use crate::link::Live;
use crate::zone::{Offset, when_ms};

enum Why {
    /// This browser folded the rows itself while the stream is down.
    Offline,
    /// A fresh fold that nobody can confirm, because the stream is down.
    Unheard { since: i64 },
    /// An old fold: the box's last, or a fetch that failed.
    Old { since: i64 },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "StaleBanner")]
pub(crate) enum Banner {
    Hidden,
    Shown { text: String },
}

impl Fold {
    /// A fold of this browser's own while the stream is up says nothing: its numbers are this
    /// moment's, and an act it holds is marked on its own row.
    pub(crate) fn banner(&self, live: Live, offsets: &[Offset]) -> Banner {
        let Fold::Shown { by, .. } = self else {
            return Banner::Hidden;
        };
        let why = match by {
            By::Cached { fetched_at } => Some(Why::Old { since: *fetched_at }),
            By::Now(Now {
                reader: Reader::Local { .. },
                ..
            }) => (live == Live::Off).then_some(Why::Offline),
            By::Now(Now {
                reader: Reader::Box { fetched_at },
                fresh,
                ..
            }) => match (fresh, live) {
                (Freshness::Fresh, Live::Unknown | Live::On) => None,
                (Freshness::Fresh, Live::Off) => Some(Why::Unheard { since: *fetched_at }),
                (Freshness::Stale, _) => Some(Why::Old { since: *fetched_at }),
            },
        };
        let Some(why) = why else {
            return Banner::Hidden;
        };
        let text = match why {
            Why::Offline => "Offline: what you see is what this device holds, and a change made elsewhere may not be here yet.".to_owned(),
            Why::Unheard { since } => format!("Stale since {} — no live updates, so a change since then would not have reached this page.", when_ms(offsets, since)),
            Why::Old { since } => format!("Stale since {} — this is the last fold this browser saw.", when_ms(offsets, since)),
        };
        Banner::Shown { text }
    }
}
