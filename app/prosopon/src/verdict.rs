//! What a host does with each of the framework's own effects while its page is hidden or let go,
//! declared here and generated into `web/src/wire/generated/prosopon.ts` as `VERDICTS`. An
//! application's effects (`Effect::Other`) declare theirs in the same words.

use viewtree::Verdict::{Drops, Performs, Waits};
use viewtree::{Owing, Verdicts};

use crate::Effect;

/// An effect without its fields: one case for each case of [`Effect`](crate::Effect) but `Other`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Again,
    Rendered,
    Get,
    Post,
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
    Mark,
    Release,
}

/// Which case an effect is: one of the framework's own, or the application's, which declares its own verdicts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Case<'a, X> {
    Framework(Kind),
    Application(&'a X),
}

impl Kind {
    /// The case of `effect`.
    #[must_use]
    pub const fn of<A, P, X>(effect: &Effect<A, P, X>) -> Case<'_, X> {
        match effect {
            Effect::Again { .. } => Case::Framework(Kind::Again),
            Effect::Rendered { .. } => Case::Framework(Kind::Rendered),
            Effect::Get { .. } => Case::Framework(Kind::Get),
            Effect::Post { .. } => Case::Framework(Kind::Post),
            Effect::Timer { .. } => Case::Framework(Kind::Timer),
            Effect::Focus { .. } => Case::Framework(Kind::Focus),
            Effect::Scroll { .. } => Case::Framework(Kind::Scroll),
            Effect::Copy { .. } => Case::Framework(Kind::Copy),
            Effect::Go { .. } => Case::Framework(Kind::Go),
            Effect::Leave { .. } => Case::Framework(Kind::Leave),
            Effect::Replace { .. } => Case::Framework(Kind::Replace),
            Effect::Back { .. } => Case::Framework(Kind::Back),
            Effect::Toast { .. } => Case::Framework(Kind::Toast),
            Effect::Offer { .. } => Case::Framework(Kind::Offer),
            Effect::Mark { .. } => Case::Framework(Kind::Mark),
            Effect::Release => Case::Framework(Kind::Release),
            Effect::Other(own) => Case::Application(own),
        }
    }

    pub const ALL: [Kind; 16] = [
        Kind::Again,
        Kind::Rendered,
        Kind::Get,
        Kind::Post,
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
        Kind::Mark,
        Kind::Release,
    ];

    /// A page that is hidden keeps what it asked for answered, waits to move what the reader sees
    /// and drops what only the page on screen may do. A page let go keeps a write and a notice,
    /// and drops the rest.
    #[must_use]
    pub const fn verdicts(self) -> Verdicts {
        match self {
            Kind::Post => Verdicts {
                hidden: Performs,
                leaving: Performs,
                owing: Owing::Answer,
            },
            Kind::Toast | Kind::Offer => Verdicts {
                hidden: Performs,
                leaving: Performs,
                owing: Owing::Nothing,
            },
            Kind::Again | Kind::Rendered | Kind::Get | Kind::Timer | Kind::Mark => Verdicts {
                hidden: Performs,
                leaving: Drops,
                owing: Owing::Nothing,
            },
            Kind::Focus | Kind::Scroll => Verdicts {
                hidden: Waits,
                leaving: Drops,
                owing: Owing::Nothing,
            },
            Kind::Copy | Kind::Go | Kind::Leave | Kind::Replace | Kind::Back | Kind::Release => {
                Verdicts {
                    hidden: Drops,
                    leaving: Drops,
                    owing: Owing::Nothing,
                }
            }
        }
    }
}

/// The TypeScript `VERDICTS` table, one row for each effect of the framework's own.
#[must_use]
pub fn typescript() -> String {
    let rows = Kind::ALL
        .iter()
        .map(|k| {
            let Verdicts {
                hidden,
                leaving,
                owing,
            } = k.verdicts();
            format!(
                "  {k:?}: {{ hidden: \"{hidden:?}\", leaving: \"{leaving:?}\", owing: \"{owing:?}\" }},\n"
            )
        })
        .collect::<Vec<_>>()
        .concat();
    format!(
        "\nexport const VERDICTS = {{\n{rows}}} as const satisfies {{ readonly [K in Effect<unknown, never>[\"type\"]]: Verdicts }}\n"
    )
}
