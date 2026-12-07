use std::collections::BTreeSet;

use serde::Serialize;
use ts_rs::TS;
use viewtree::Subs;

use crate::never::Never;
use crate::slot::Slot;

/// What a page listens to; equal sources are one listener. `L` names the readings the host keeps
/// of its own and `K` the keys it hands a page; the application declares both.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
#[ts(concrete(L = Never, K = Never))]
pub enum Sub<L, K> {
    /// `Input::Held` whenever the GET of `path` moves.
    Hold { path: String },
    Watch {
        #[ts(type = "Local")]
        local: L,
    },
    /// `Input::Heard` for each frame, `Opened` and `Lost`.
    Stream { path: String },
    /// `Input::Heard` with a `Keyed` for each key pressed.
    Keys {
        #[ts(type = "Array<KeyKind>")]
        keys: BTreeSet<K>,
    },
    /// `Input::Answered` once at `instant`, epoch ms.
    At {
        #[ts(type = "number")]
        instant: i64,
    },
    /// `Input::Answered` at every animation frame.
    Frames,
}

/// The sources of a page at one model.
pub type Listening<H, A, L, K, S = Never> = Subs<Slot<H, A, S>, Sub<L, K>>;

/// A source and the slot it is named by; each constructor pairs the slot case its source makes.
pub type Listens<H, A, L, K, S = Never> = (Slot<H, A, S>, Sub<L, K>);

#[must_use]
pub fn hold<H, A, L, K, S>(ask: H, path: String) -> Listens<H, A, L, K, S> {
    (Slot::Held(ask), Sub::Hold { path })
}

#[must_use]
pub fn watch<H, A, L, K, S>(ask: H, local: L) -> Listens<H, A, L, K, S> {
    (Slot::Held(ask), Sub::Watch { local })
}

#[must_use]
pub fn stream<H, A, L, K, S>(ask: S, path: String) -> Listens<H, A, L, K, S> {
    (Slot::Streamed(ask), Sub::Stream { path })
}

#[must_use]
pub fn keys<H, A, L, K, S>(ask: S, keys: BTreeSet<K>) -> Listens<H, A, L, K, S> {
    (Slot::Streamed(ask), Sub::Keys { keys })
}

#[must_use]
pub fn at<H, A, L, K, S>(ask: A, instant: i64) -> Listens<H, A, L, K, S> {
    (Slot::Asked(ask), Sub::At { instant })
}

#[must_use]
pub fn frames<H, A, L, K, S>(ask: A) -> Listens<H, A, L, K, S> {
    (Slot::Asked(ask), Sub::Frames)
}
