//! Briefings: the secretary's morning briefs, newest first, and the files saved before them.

use suzatary_api::wire::BriefingsPayload;
use viewtree::{Node, view};

use crate::chrome::{Masthead, empty};
use crate::named::Names;
use crate::places::{Place, Question};
use crate::reading::{FOLDS, Folded, Msg, View};
use crate::zone::Offset;
use components::{Folds, Go, Title, item, rows};
use prosopon::{Nothing, answered};
use viewtree::Answer;
use viewtree::gap::Mark;

#[derive(Debug, Clone)]
pub enum Briefings {}

fn row(date: &str, words: u32, title: &str) -> Node<Msg> {
    item(Title::new(title).facts([date.to_owned(), format!("{words} words")]))
        .opens(Go::Link(Place::Briefing(date).href()))
        .draw(Mark::Quiet)
}

impl View for Briefings {
    type At = Nothing;
    type Of = BriefingsPayload;
    const CLASS: &'static str = "briefingspage";
    const MASTHEAD: Masthead = Masthead::Destination;

    fn path(_: &Nothing) -> String {
        Question::Briefings.path()
    }

    fn read(a: Answer) -> Result<BriefingsPayload, String> {
        answered(a)
    }

    fn title(_: &Nothing, _: Option<&BriefingsPayload>) -> String {
        "Briefings".to_owned()
    }

    fn legend(_: &Nothing, _: &[Offset], _: Option<&BriefingsPayload>) -> Option<String> {
        Some("The secretary's morning brief, every day at 07:03, newest first.".to_owned())
    }

    fn body(
        _: &Nothing,
        _: &[Offset],
        _: Names<'_>,
        p: &BriefingsPayload,
        _: &Folds<Folded, FOLDS>,
    ) -> Vec<Node<Msg>> {
        let briefs = if p.briefs.is_empty() {
            empty("No morning brief has been written yet.")
        } else {
            rows(p.briefs.iter().map(|b| {
                let key = format!("{}/{}", b.conversation, b.turn);
                (key, row(&b.date, b.words, &b.title))
            }))
            .into()
        };
        let mut out = vec![briefs];
        if !p.briefings.is_empty() {
            out.extend([
                view! { H2 ["Saved before 11 September 2026"] },
                rows(
                    p.briefings
                        .iter()
                        .map(|b| (b.date.as_str(), row(&b.date, b.words, &b.title))),
                )
                .into(),
            ]);
        }
        out
    }
}
