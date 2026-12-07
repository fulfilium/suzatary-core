//! What the host does with each effect while its page is hidden or let go, declared here and
//! generated into `web/src/wire/generated/pages.ts`; no table of the web holds it.

use viewtree::Verdict::{Drops, Performs, Waits};
use viewtree::{Owing, Verdict, Verdicts};

use crate::runtime::{AppEffect, Effect};

/// An effect without its fields: one case for each case of [`Effect`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Again,
    AgainWindow,
    Rendered,
    Get,
    Post,
    NewKey,
    Keep,
    Sync,
    Act,
    Endorse,
    Timer,
    Focus,
    Scroll,
    Copy,
    Go,
    Leave,
    Replace,
    Back,
    Toast,
    Offer,
    Core,
    Reset,
    Mark,
    Release,
    Press,
    Screenshots,
}

impl Kind {
    pub const ALL: [Kind; 26] = [
        Kind::Again,
        Kind::AgainWindow,
        Kind::Rendered,
        Kind::Get,
        Kind::Post,
        Kind::NewKey,
        Kind::Keep,
        Kind::Sync,
        Kind::Act,
        Kind::Endorse,
        Kind::Timer,
        Kind::Focus,
        Kind::Scroll,
        Kind::Copy,
        Kind::Go,
        Kind::Leave,
        Kind::Replace,
        Kind::Back,
        Kind::Toast,
        Kind::Offer,
        Kind::Core,
        Kind::Reset,
        Kind::Mark,
        Kind::Release,
        Kind::Press,
        Kind::Screenshots,
    ];

    /// Hidden, a page reads, writes and says how a write went; what moves the screen waits for it
    /// to be drawn, and what moves the address, or the clipboard, which wants the person's
    /// gesture, drops. A page let go keeps only its writes and what tells the person how they went:
    /// a write in flight is the person's, and a refusal is a toast whatever page is on screen.
    #[must_use]
    pub const fn verdicts(self) -> Verdicts {
        match self {
            Kind::Post | Kind::NewKey | Kind::Act | Kind::Endorse => kept(Performs, Owing::Answer),
            Kind::Toast | Kind::Offer | Kind::Screenshots => kept(Performs, Owing::Nothing),
            Kind::Again
            | Kind::AgainWindow
            | Kind::Rendered
            | Kind::Get
            | Kind::Keep
            | Kind::Sync
            | Kind::Timer
            | Kind::Core
            | Kind::Reset
            | Kind::Mark => gone(Performs),
            Kind::Focus | Kind::Scroll => gone(Waits),
            Kind::Copy
            | Kind::Go
            | Kind::Leave
            | Kind::Replace
            | Kind::Back
            | Kind::Release
            | Kind::Press => gone(Drops),
        }
    }

    /// The name the effect's `type` tag carries.
    #[must_use]
    pub fn name(self) -> String {
        format!("{self:?}")
    }

    /// The case of `effect`.
    #[must_use]
    pub const fn of<A>(effect: &Effect<A>) -> Kind {
        match effect {
            Effect::Again { .. } => Kind::Again,
            Effect::Other(AppEffect::AgainWindow { .. }) => Kind::AgainWindow,
            Effect::Rendered { .. } => Kind::Rendered,
            Effect::Get { .. } => Kind::Get,
            Effect::Post { .. } => Kind::Post,
            Effect::Other(AppEffect::NewKey { .. }) => Kind::NewKey,
            Effect::Other(AppEffect::Keep { .. }) => Kind::Keep,
            Effect::Other(AppEffect::Sync) => Kind::Sync,
            Effect::Other(AppEffect::Act { .. }) => Kind::Act,
            Effect::Other(AppEffect::Endorse { .. }) => Kind::Endorse,
            Effect::Timer { .. } => Kind::Timer,
            Effect::Focus { .. } => Kind::Focus,
            Effect::Scroll { .. } => Kind::Scroll,
            Effect::Copy { .. } => Kind::Copy,
            Effect::Go { .. } => Kind::Go,
            Effect::Leave { .. } => Kind::Leave,
            Effect::Replace { .. } => Kind::Replace,
            Effect::Back { .. } => Kind::Back,
            Effect::Toast { .. } => Kind::Toast,
            Effect::Offer { .. } => Kind::Offer,
            Effect::Other(AppEffect::Core { .. }) => Kind::Core,
            Effect::Other(AppEffect::Reset { .. }) => Kind::Reset,
            Effect::Mark { .. } => Kind::Mark,
            Effect::Release => Kind::Release,
            Effect::Other(AppEffect::Press { .. }) => Kind::Press,
            Effect::Other(AppEffect::Screenshots { .. }) => Kind::Screenshots,
        }
    }
}

/// A page let go still performs the effect.
const fn kept(hidden: Verdict, owing: Owing) -> Verdicts {
    Verdicts {
        hidden,
        leaving: Performs,
        owing,
    }
}

/// A page let go drops the effect.
const fn gone(hidden: Verdict) -> Verdicts {
    Verdicts {
        hidden,
        leaving: Drops,
        owing: Owing::Nothing,
    }
}

/// The TypeScript `VERDICTS` table that `web/src/host` reads, one row for each effect.
#[must_use]
pub fn typescript() -> String {
    let word = |v: &dyn std::fmt::Debug| format!("\"{v:?}\"");
    let rows = Kind::ALL
        .iter()
        .map(|k| {
            let v = k.verdicts();
            let (hidden, leaving, owing) = (word(&v.hidden), word(&v.leaving), word(&v.owing));
            format!(
                "  {}: {{ hidden: {hidden}, leaving: {leaving}, owing: {owing} }},\n",
                k.name()
            )
        })
        .collect::<Vec<_>>()
        .concat();
    format!(
        "export const VERDICTS = {{\n{rows}}} as const satisfies {{ readonly [K in Effect<unknown>[\"type\"]]: Verdicts }}\n"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use ts_rs::TS;

    fn named(wanted: impl Fn(Verdicts) -> bool) -> Vec<String> {
        Kind::ALL
            .iter()
            .filter(|k| wanted(k.verdicts()))
            .map(|k| k.name())
            .collect()
    }

    #[test]
    fn the_kinds_are_the_effects_the_host_is_told_of() {
        let declared = format!("{}{}", Effect::<()>::decl(), AppEffect::<()>::decl());
        let tags = declared.matches("\"type\": \"").count();
        assert_eq!(tags, Kind::ALL.len(), "{declared}");
        for k in Kind::ALL {
            assert!(
                declared.contains(&format!("\"type\": \"{}\"", k.name())),
                "{k:?}"
            );
        }
    }

    #[test]
    fn each_effect_declares_what_happens_to_it_hidden_and_let_go() {
        let hidden = |v: Verdict| move |x: Verdicts| x.hidden == v;
        assert_eq!(
            named(hidden(Verdict::Drops)),
            ["Copy", "Go", "Leave", "Replace", "Back", "Release", "Press"]
        );
        assert_eq!(named(hidden(Verdict::Waits)), ["Focus", "Scroll"]);
        assert_eq!(
            named(|x| x.leaving == Verdict::Performs),
            [
                "Post",
                "NewKey",
                "Act",
                "Endorse",
                "Toast",
                "Offer",
                "Screenshots"
            ]
        );
        assert_eq!(
            named(|x| x.owing == Owing::Answer),
            ["Post", "NewKey", "Act", "Endorse"]
        );
        assert_eq!(named(|x| x.leaving == Verdict::Waits), Vec::<String>::new());
    }
}
