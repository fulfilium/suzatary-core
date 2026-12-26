//! The parts a page names and the host draws (`web/src/pages/parts.ts`).

use serde::Serialize;
use suzatary_base::thirty::{Drawn, Fork};
use suzatary_topics::wire::topics::Speaker;
use ts_rs::TS;
use viewtree::Node;
use viewtree::node::foreign;

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "type")]
pub enum Part {
    Mark {
        mark: Mark,
    },
    /// A fraction in [0, 1].
    Pie {
        share: f64,
        kind: PieKind,
        motion: PieMotion,
    },
    /// Typst's HTML through the tripwire (`web/src/rich.ts`), or its source as text.
    Rich {
        html: Option<String>,
        text: String,
        class: String,
    },
    /// One block of a model's answer.
    Answer {
        words: crate::worded::Worded,
    },
    /// A stranger's or a model's words, as text nodes, links and chips.
    Prose {
        tag: Tag,
        class: String,
        runs: Vec<ProseRun>,
        /// The conversation a chip's tap reveals its value in; none for mail.
        conversation: Option<String>,
    },
    /// Seconds since `since`, epoch milliseconds.
    Elapsed {
        lead: String,
        #[ts(type = "number")]
        since: i64,
    },
    Editor {
        field: String,
        text: String,
    },
    Curve {
        drawn: Drawn,
    },
    Fork {
        fork: Fork,
    },
    TypstView {
        state: crate::typstlist::State,
    },
    /// A square QR code, row by row.
    Qr {
        dark: Vec<bool>,
    },
}

/// What a pie's share is: a judgement wears the fulfillment colours at its own value, and a progress
/// wears the accent, so a pull at 10% never looks urgent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub(crate) enum PieKind {
    Judgement,
    Neutral,
}

/// How a pie reaches a new share: a pie that the person drags, or that the page itself steps a frame at a time,
/// follows at once; any other settles to it in the time the look gives a layer that enters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub(crate) enum PieMotion {
    Settles,
    Follows,
}

/// A mark the host draws in SVG.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Mark {
    Outline,
    Chevron,
    Rule,
    Loadmark,
    Search,
    Diamond,
    Send,
    Clip,
    Check,
    Cross,
    Plus,
    Doc,
    Lock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "lowercase")]
#[ts(rename = "ProseTag")]
pub(crate) enum Tag {
    Div,
    P,
    Pre,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub(crate) enum ProseRun {
    Text {
        text: String,
    },
    Reference(ReferenceRun),
    /// Linked only in the box's own words: a crafted mail could aim a model's at a tap.
    Url {
        url: String,
    },
    /// A held number's placeholder, drawn as the chip a tap reveals.
    HeldNumber {
        kind: String,
        /// Its last digits, `""` for a value too short to show any.
        digits: String,
        reach: HeldReach,
    },
    HeldFile {
        name: String,
        size: String,
        reach: HeldReach,
    },
}

/// A reference as the words of what it names, and the place it leads to where it has one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
pub(crate) struct ReferenceRun {
    pub(crate) class: String,
    pub(crate) href: Option<String>,
    pub(crate) words: String,
    pub(crate) state: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub(crate) enum HeldReach {
    Withheld,
    Revealable { handle: String },
}

/// A turn's speaker, as the host marks its words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Who {
    Person,
    Model,
    Verb,
    Act,
    Box,
}

impl Who {
    #[must_use]
    pub(crate) const fn name(self) -> &'static str {
        match self {
            Who::Person => "person",
            Who::Model => "model",
            Who::Verb => "verb",
            Who::Act => "act",
            Who::Box => "box",
        }
    }

    #[must_use]
    pub(crate) const fn of(s: &Speaker) -> Who {
        match s {
            Speaker::Person { .. } => Who::Person,
            Speaker::Model { .. } => Who::Model,
            Speaker::Verb { .. } => Who::Verb,
            Speaker::Act { .. } => Who::Act,
            Speaker::Box { .. } => Who::Box,
        }
    }
}

/// `key` names the part among its siblings, so new props reach the same part.
#[must_use]
pub(crate) fn part<M>(key: impl Into<String>, p: &Part) -> Node<M> {
    foreign(
        "part",
        key,
        serde_json::to_string(p).expect("a part's fields are strings, numbers and lists"),
    )
}
