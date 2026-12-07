use serde::Serialize;
use ts_rs::TS;
use viewtree::Scroll;
use viewtree::asks::Handle;

use crate::never::Never;
use crate::slot::Slot;

/// What a page asks the host to do once. `A` names the asks, `P` is what a POST carries, and `X`
/// holds the effects only one application's host performs (`Other`), so that the host's common
/// verbs stay one vocabulary beside them.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "type")]
#[ts(concrete(P = Never, X = Never))]
pub enum Effect<A, P, X> {
    Again {
        path: String,
    },
    /// HTML the box rendered, kept under its block's key.
    Rendered {
        pairs: Vec<(String, String)>,
    },
    Get {
        ask: A,
        path: String,
    },
    Post {
        ask: A,
        path: String,
        #[ts(type = "unknown")]
        body: P,
    },
    /// Answered with the instant in epoch ms, `after` ms from now.
    Timer {
        ask: A,
        after: u32,
    },
    /// Focus the field marked `data-field` after this step's patches, caret at the end.
    Focus {
        field: String,
    },
    /// Applied in the frame after this step's patches, unless the reader moved it since.
    Scroll {
        to: Scroll,
    },
    Copy {
        text: String,
    },
    Go {
        href: String,
    },
    /// Leave the app for a path the box serves, as a document load.
    Leave {
        href: String,
    },
    /// Go in place of this page, so Back skips it.
    Replace {
        href: String,
    },
    Back {
        fallback: String,
    },
    Toast {
        words: String,
    },
    /// A toast with one button, whose press answers `ask` with `null`.
    Offer {
        words: String,
        label: String,
        ask: A,
    },
    /// A performance mark, after the layout of this step's patches.
    Mark {
        name: String,
    },
    /// Let this page's tile go.
    Release,
    /// An effect of the application's own, spelled as its own tagged sum.
    #[serde(untagged)]
    Other(#[ts(type = "AppEffect<A>")] X),
}

/// The asks an application's own effects name, which [`Effect::map`] maps as it maps the rest.
pub trait Asks<A, B> {
    /// The same effects with each ask `f` names.
    type Mapped;

    fn map(self, f: &mut impl FnMut(A) -> B) -> Self::Mapped;
}

impl<A, P, X> Effect<A, P, X> {
    /// The effect with each ask `f` names.
    pub fn map<B>(self, mut f: impl FnMut(A) -> B) -> Effect<B, P, X::Mapped>
    where
        X: Asks<A, B>,
    {
        match self {
            Effect::Again { path } => Effect::Again { path },
            Effect::Rendered { pairs } => Effect::Rendered { pairs },
            Effect::Get { ask, path } => Effect::Get { ask: f(ask), path },
            Effect::Post { ask, path, body } => Effect::Post {
                ask: f(ask),
                path,
                body,
            },
            Effect::Timer { ask, after } => Effect::Timer { ask: f(ask), after },
            Effect::Focus { field } => Effect::Focus { field },
            Effect::Scroll { to } => Effect::Scroll { to },
            Effect::Copy { text } => Effect::Copy { text },
            Effect::Go { href } => Effect::Go { href },
            Effect::Leave { href } => Effect::Leave { href },
            Effect::Replace { href } => Effect::Replace { href },
            Effect::Back { fallback } => Effect::Back { fallback },
            Effect::Toast { words } => Effect::Toast { words },
            Effect::Offer { words, label, ask } => Effect::Offer {
                words,
                label,
                ask: f(ask),
            },
            Effect::Mark { name } => Effect::Mark { name },
            Effect::Release => Effect::Release,
            Effect::Other(own) => Effect::Other(own.map(&mut f)),
        }
    }
}

/// The effect as the host reads it: each ask as the handle `ask` gives its slot.
pub fn told<H, A, S, P, X: Asks<A, Handle>>(
    effect: Effect<A, P, X>,
    mut ask: impl FnMut(Slot<H, A, S>) -> Handle,
) -> Effect<Handle, P, X::Mapped> {
    effect.map(|a| ask(Slot::Asked(a)))
}
