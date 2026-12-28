use serde::Serialize;
use ts_rs::TS;

use super::{BannerAsk, By, Fold, Freshness, Now, Reader};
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
    pub(crate) fn banner(&self, BannerAsk { link, offsets }: BannerAsk) -> Banner {
        let Fold::Shown { by, .. } = self else {
            return Banner::Hidden;
        };
        let last = |since| {
            format!(
                "Stale since {} — this is the last fold this browser saw.",
                when_ms(&offsets, since)
            )
        };
        let text = match by {
            By::Cached { fetched_at } => last(*fetched_at),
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
