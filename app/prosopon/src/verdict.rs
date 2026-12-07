//! What a host does with each of the framework's own effects while its page is hidden or let go,
//! declared here and generated into `web/src/wire/generated/prosopon.ts` as `VERDICTS`. An
//! application's effects (`Effect::Other`) declare theirs in the same words.

use viewtree::Verdict::{Drops, Performs, Waits};
use viewtree::{Owing, Verdicts};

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

impl Kind {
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

    /// The name the effect's `type` tag carries.
    #[must_use]
    pub fn name(self) -> String {
        format!("{self:?}")
    }
}

/// The TypeScript `VERDICTS` table, one row for each effect of the framework's own.
#[must_use]
pub fn typescript() -> String {
    let word = |v: &dyn std::fmt::Debug| format!("\"{v:?}\"");
    let rows: String = Kind::ALL
        .iter()
        .map(|k| {
            let v = k.verdicts();
            let (hidden, leaving, owing) = (word(&v.hidden), word(&v.leaving), word(&v.owing));
            format!(
                "  {}: {{ hidden: {hidden}, leaving: {leaving}, owing: {owing} }},\n",
                k.name()
            )
        })
        .collect();
    format!(
        "\nexport const VERDICTS = {{\n{rows}}} as const satisfies {{ readonly [K in Effect<unknown, never>[\"type\"]]: Verdicts }}\n"
    )
}
