//! One day's briefing, rendered by the box: the secretary's brief, or the saved Typst file.

use prodrome_json::FromJson;
use suzatary_api::wire::{BriefingDay, BriefingPayload};
use suzatary_base::reference::{Reference, mentions};
use ts_rs::TS;
use viewtree::{Node, view};

use crate::chrome::{rich, told};
use crate::named::Names;
use crate::places::{Place, Question};
use crate::reading::{FOLDS, Folded, Msg, View};
use crate::zone::Offset;
use components::{Disclosure, Fold, Folds};
use prosopon::answered;
use viewtree::Answer;

/// The path's word for the owner's day now; the box resolves it.
pub const TODAY: &str = "today";

#[derive(Debug, Clone, FromJson, TS)]
#[ts(rename = "BriefingAt")]
pub struct At {
    /// `YYYY-MM-DD`.
    pub date: String,
}

/// The box says `None` with a 404.
#[derive(Debug, Clone)]
pub enum Day {
    Written(BriefingPayload),
    None,
}

#[derive(Debug, Clone)]
pub enum Briefing {}

impl View for Briefing {
    type At = At;
    type Of = Day;
    const CLASS: &'static str = "briefingpage";
    const SHAPE: crate::chrome::Shape = crate::chrome::Shape::Lines;

    fn path(a: &At) -> String {
        Question::Briefing(&a.date).path()
    }

    fn back(_: &At) -> Option<(&'static str, Place<'_>)> {
        Some(("Briefings", Place::Briefings))
    }

    // The box decides the kind: a brief wins over a saved file.
    fn read(a: Answer) -> Result<Day, String> {
        match a {
            Answer::Refused { status: 404, .. } => Ok(Day::None),
            read @ (Answer::Done { .. } | Answer::Refused { .. } | Answer::Unreached) => {
                answered(read).map(Day::Written)
            }
        }
    }

    fn title(a: &At, _: Option<&Day>) -> String {
        if a.date == TODAY {
            "Today".to_owned()
        } else {
            a.date.clone()
        }
    }

    fn body(
        a: &At,
        _: &[Offset],
        names: Names<'_>,
        d: &Day,
        folds: &Folds<Folded, FOLDS>,
    ) -> Vec<Node<Msg>> {
        let mut out = Self::day(a, names, d, folds);
        out.push(told(
            "earlierbriefings",
            components::link("Earlier briefings", Place::Briefings.href()),
        ));
        out
    }

    fn mentions(d: &Day) -> Vec<Reference> {
        match d {
            Day::Written(BriefingPayload {
                day: BriefingDay::Brief { text, .. },
                ..
            }) => mentions(text),
            Day::Written(_) | Day::None => Vec::new(),
        }
    }
}

impl Briefing {
    fn day(a: &At, names: Names<'_>, d: &Day, folds: &Folds<Folded, FOLDS>) -> Vec<Node<Msg>> {
        let Day::Written(p) = d else {
            return vec![told(
                "",
                if a.date == TODAY {
                    "No briefing has been written yet today."
                } else {
                    "No briefing was written for this day."
                },
            )];
        };
        match &p.day {
            BriefingDay::Brief {
                conversation,
                text,
                blocks,
                ..
            } => {
                let reply = Place::Conversation {
                    id: conversation,
                    reference: "",
                    focus: false,
                    at: None,
                };
                vec![
                    crate::answer::blocks(blocks, names, crate::chrome::Chips::None, Msg::Copy),
                    crate::answer::more(
                        crate::answer::copies(
                            text,
                            blocks,
                            Msg::Copy,
                            folding(folds, Folded::AsText, "turnsource"),
                        ),
                        folding(folds, Folded::More, "turnmenu"),
                        false,
                    )
                    .unwrap_or_else(|| viewtree::node::text("")),
                    told(
                        "",
                        [
                            components::link("Reply in the conversation", reply.href()),
                            ", where its proposals are.".into(),
                        ],
                    ),
                ]
            }
            BriefingDay::Saved { source, rich: html } => vec![
                rich(html.as_deref(), source, "todobody"),
                told(
                    "",
                    if html.is_some() {
                        "Rendered by typst."
                    } else {
                        "Shown as typst markup source. Nothing has rendered it."
                    },
                ),
                // The source stays reachable even when the rendering came through.
                view! { Div "why" [
                    Disclosure::new("Source", folds.of(&Folded::Source, Fold::Shut), "briefingsource")
                        .drawn("", Msg::Fold(Folded::Source, folds.of(&Folded::Source, Fold::Shut).flip()), || vec![view! { Pre "briefingsource" [source.as_str()] }]),
                ] },
            ],
        }
    }
}

/// One of the answer's folds as this page keeps it.
fn folding(folds: &Folds<Folded, FOLDS>, fold: Folded, id: &str) -> crate::answer::Folding<Msg> {
    let now = folds.of(&fold, Fold::Shut);
    crate::answer::Folding {
        id: id.to_owned(),
        fold: now,
        flip: Msg::Fold(fold, now.flip()),
    }
}
