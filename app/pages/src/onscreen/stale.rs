use serde::Serialize;
use ts_rs::TS;

use super::{Asked, BannerAsk, By, Fold, Freshness, Now, Reader};
use crate::link::Live;
use crate::zone::when_ms;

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
    #[must_use]
    pub fn banner(&self, BannerAsk { link, offsets }: BannerAsk) -> Banner {
        let Fold::Shown { by, .. } = self else {
            return Banner::Hidden;
        };
        let last = |since| format!("This list is from {}.", when_ms(&offsets, since));
        let text = match by {
            // The box's answer replaces this list in place, so nothing is said while it is on its
            // way: a line that left again would move every row.
            By::Cached { fetched_at, asked } => match (asked, link.live()) {
                (Asked::Waiting, Live::Unknown | Live::On) => return Banner::Hidden,
                (Asked::Waiting, Live::Off) | (Asked::Failed, _) => last(*fetched_at),
            },
            By::Now(Now {
                reader: Reader::Local { .. },
                ..
            }) => match link.live() {
                Live::Unknown | Live::On => return Banner::Hidden,
                Live::Off => "Offline: what you see is what this device holds, and a change made elsewhere may not be here yet.".to_owned(),
            },
            By::Now(Now {
                reader: Reader::Box { fetched_at },
                fresh,
                ..
            }) => match (fresh, link.live()) {
                (Freshness::Fresh, Live::Unknown | Live::On) => return Banner::Hidden,
                (Freshness::Fresh, Live::Off) => format!(
                    "Stale since {} — no live updates, so a change since then would not have reached this page.",
                    when_ms(&offsets, *fetched_at)
                ),
                (Freshness::Stale, _) => last(*fetched_at),
            },
        };
        Banner::Shown { text }
    }
}
