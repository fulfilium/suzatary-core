//! What the host does with each effect while its page is hidden or let go, generated into
//! `web/src/wire/generated/pages.ts`; no table of the web holds it. The framework's own effects
//! declare theirs in `prosopon::verdict`, so this file declares only this application's.

use prosopon::verdict::Case;
use viewtree::Verdict::{Drops, Performs, Waits};
use viewtree::{Owing, Verdicts};

use crate::runtime::{AppEffect, Effect};

/// An effect without its fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Framework(prosopon::verdict::Kind),
    AgainWindow,
    NewKey,
    Now,
    SetRegister,
    Sync,
    PhoneSettings,
    Act,
    Seal,
    Put,
    Hold,
    LetGo,
    ForgetSecret,
    Core,
    Reset,
    Undoable,
    Shut,
    Press,
    Restore,
    Strip,
}

/// A page let go still performs the effect.
const fn kept(hidden: viewtree::Verdict, owing: Owing) -> Verdicts {
    Verdicts {
        hidden,
        leaving: Performs,
        owing,
    }
}

/// A page let go drops the effect.
const fn gone(hidden: viewtree::Verdict) -> Verdicts {
    Verdicts {
        hidden,
        leaving: Drops,
        owing: Owing::Nothing,
    }
}

impl Kind {
    const OWN: [Kind; 19] = [
        Kind::AgainWindow,
        Kind::NewKey,
        Kind::Now,
        Kind::SetRegister,
        Kind::Sync,
        Kind::PhoneSettings,
        Kind::Act,
        Kind::Seal,
        Kind::Put,
        Kind::Hold,
        Kind::LetGo,
        Kind::ForgetSecret,
        Kind::Core,
        Kind::Reset,
        Kind::Undoable,
        Kind::Shut,
        Kind::Press,
        Kind::Restore,
        Kind::Strip,
    ];

    /// Every effect: the framework's, then this application's.
    pub fn all() -> impl Iterator<Item = Kind> {
        prosopon::verdict::Kind::ALL
            .into_iter()
            .map(Kind::Framework)
            .chain(Kind::OWN)
    }

    /// This application's effects: a write answers, and what moves the screen or the address
    /// does what the framework's like effects do.
    #[must_use]
    pub const fn verdicts(self) -> Verdicts {
        match self {
            Kind::Framework(k) => k.verdicts(),
            Kind::NewKey | Kind::Act | Kind::Seal | Kind::Put | Kind::Undoable => {
                kept(Performs, Owing::Answer)
            }
            Kind::Now | Kind::Hold | Kind::LetGo | Kind::ForgetSecret => {
                kept(Performs, Owing::Nothing)
            }
            Kind::AgainWindow
            | Kind::SetRegister
            | Kind::Sync
            | Kind::PhoneSettings
            | Kind::Core
            | Kind::Reset
            | Kind::Strip => gone(Performs),
            Kind::Press | Kind::Shut => gone(Drops),
            Kind::Restore => gone(Waits),
        }
    }

    /// The name the effect's `type` tag carries.
    #[must_use]
    pub fn name(self) -> String {
        match self {
            Kind::Framework(k) => format!("{k:?}"),
            own => format!("{own:?}"),
        }
    }

    /// The case of `effect`.
    #[must_use]
    pub const fn of<A>(effect: &Effect<A>) -> Kind {
        match prosopon::verdict::Kind::of(effect) {
            Case::Framework(k) => Kind::Framework(k),
            Case::Application(AppEffect::AgainWindow { .. }) => Kind::AgainWindow,
            Case::Application(AppEffect::NewKey { .. }) => Kind::NewKey,
            Case::Application(AppEffect::Now { .. }) => Kind::Now,
            Case::Application(AppEffect::SetRegister { .. }) => Kind::SetRegister,
            Case::Application(AppEffect::Sync) => Kind::Sync,
            Case::Application(AppEffect::PhoneSettings) => Kind::PhoneSettings,
            Case::Application(AppEffect::Act { .. }) => Kind::Act,
            Case::Application(AppEffect::Seal { .. }) => Kind::Seal,
            Case::Application(AppEffect::Put { .. }) => Kind::Put,
            Case::Application(AppEffect::Hold { .. }) => Kind::Hold,
            Case::Application(AppEffect::LetGo { .. }) => Kind::LetGo,
            Case::Application(AppEffect::ForgetSecret { .. }) => Kind::ForgetSecret,
            Case::Application(AppEffect::Core { .. }) => Kind::Core,
            Case::Application(AppEffect::Reset { .. }) => Kind::Reset,
            Case::Application(AppEffect::Undoable { .. }) => Kind::Undoable,
            Case::Application(AppEffect::Shut) => Kind::Shut,
            Case::Application(AppEffect::Press { .. }) => Kind::Press,
            Case::Application(AppEffect::Restore { .. }) => Kind::Restore,
            Case::Application(AppEffect::Strip { .. }) => Kind::Strip,
        }
    }
}

/// The TypeScript `VERDICTS` table that `web/src/host` reads, one row for each effect.
#[must_use]
pub fn typescript() -> String {
    let word = |v: &dyn std::fmt::Debug| format!("\"{v:?}\"");
    let rows = Kind::all()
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
    use viewtree::Verdict;

    fn named(wanted: impl Fn(Verdicts) -> bool) -> Vec<String> {
        let mut names: Vec<String> = Kind::all()
            .filter(|k| wanted(k.verdicts()))
            .map(Kind::name)
            .collect();
        names.sort();
        names
    }

    #[test]
    fn the_kinds_are_the_effects_the_host_is_told_of() {
        let declared = format!("{}{}", Effect::<()>::decl(), AppEffect::<()>::decl());
        let tags = declared.matches("\"type\": \"").count();
        assert_eq!(tags, Kind::all().count(), "{declared}");
        for k in Kind::all() {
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
            ["Back", "Copy", "Go", "Leave", "Press", "Replace", "Shut"]
        );
        assert_eq!(
            named(hidden(Verdict::Waits)),
            ["Focus", "Restore", "Scroll"]
        );
        assert_eq!(
            named(|x| x.leaving == Verdict::Performs),
            [
                "Act",
                "Announce",
                "Forget",
                "ForgetSecret",
                "Hold",
                "Keep",
                "LetGo",
                "NewKey",
                "Now",
                "Post",
                "Put",
                "Seal",
                "Toast",
                "Undoable"
            ]
        );
        assert_eq!(
            named(|x| x.owing == Owing::Answer),
            [
                "Act", "Forget", "Keep", "NewKey", "Post", "Put", "Seal", "Undoable"
            ]
        );
        assert_eq!(named(|x| x.leaving == Verdict::Waits), Vec::<String>::new());
    }
}
