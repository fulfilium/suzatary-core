//! Briefings: the secretary's morning briefs, newest first, and the files saved before them.

use suzatary_api::wire::BriefingsPayload;
use viewtree::{Node, view};

use crate::chrome::Masthead;
use crate::listed::{Fact, Line, Press, listed};
use crate::named::Names;
use crate::places::{Place, Question};
use crate::reading::{FOLDS, Folded, Msg, View};
use crate::zone::Offset;
use components::Folds;
use prosopon::{Nothing, answered};
use std::convert::Infallible;
use viewtree::Answer;

#[derive(Debug, Clone)]
pub enum Briefings {}

fn row(date: &str, words: u32, title: &str) -> Line<Infallible> {
    Line {
        title: title.to_owned(),
        facts: vec![
            Fact::Words(date.to_owned()),
            Fact::Words(format!("{words} words")),
        ],
        opens: Some(Place::Briefing(date).href()),
        press: Press::Without,
    }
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
        let briefs = p.briefs.iter().map(|b| {
            let name = format!("{}/{}", b.conversation, b.turn);
            (name, row(&b.date, b.words, &b.title))
        });
        let mut out = vec![listed(
            "briefs",
            briefs.collect(),
            "No morning brief has been written yet.",
            |_, never| match never {},
        )];
        if !p.briefings.is_empty() {
            let saved = p
                .briefings
                .iter()
                .map(|b| (b.date.clone(), row(&b.date, b.words, &b.title)));
            out.extend([
                view! { H2 ["Saved before 11 September 2026"] },
                listed("briefs", saved.collect(), "", |_, never| match never {}),
            ]);
        }
        out
    }
}
