//! About: what the app claims, the archive, the version the box runs, and its releases.

use suzatary_api::wire::ReleasesPayload;
use suzatary_cards::wire::cards::AboutPayload;
use viewtree::kit::Reading;
use viewtree::node::{Never, text};
use viewtree::reads::{Defines, Head, Page, head, page, read};
use viewtree::{Node, question, view};

use crate::chrome::para;
use crate::{chrome::link, places::Place, releases};

question!(Running, "/api/about", AboutPayload);
question!(Released, "/api/releases", ReleasesPayload);

/// What the box runs, and the releases, which a refusal says in the page and loses nothing else.
pub struct About;

type Answers = (AboutPayload, Reading<ReleasesPayload>);

impl Defines for About {
    type T = Answers;

    fn page() -> Page<Answers> {
        let reads = read(&Running).zip(read(&Released).reading());
        page(claims(head("About")), reads, view)
    }
}

fn claims(head: Head<Never>) -> Head<Never> {
    let prose = |words: Vec<Node<Never>>| para("aboutprose", words);
    head.text(view! { H2 ["One evaluator, on two machines"] })
        .text(prose(vec![text(
            "Everything on these pages is folded from the event chain by the server — and this browser runs the same core (prodrome, compiled to WebAssembly), so it can check that for itself: it samples each todo's thirty days itself, and when the network is gone it folds the objects it is holding rather than showing you yesterday's numbers. One evaluator, on two machines.",
        )]))
        .text(prose(vec![text(
            "The browser computes no fulfillment of its own: every number on screen is one the core produced, on the box or in this tab. Low means urgent, everywhere a number appears.",
        )]))
        .text(prose(vec![text(
            "Every number can be explained: a todo's page has \"Why this number\".",
        )]))
        .text(view! { H2 ["Archive"] })
        .text(prose(vec![
            text(
                "The morning brief is a secretary conversation since 11 September 2026. The briefings saved before that are still here: ",
            ),
            link("", Place::Briefings, "saved briefings"),
            text("."),
        ]))
        .text(view! { H2 ["Version"] })
}

/// Only the box can say what it runs: never this module's own idea.
fn version(p: &AboutPayload) -> Node<Never> {
    let built = if p.build == "dev" {
        ", a development build outside the flake.".to_owned()
    } else {
        format!(", built from revision {}.", p.build)
    };
    view! { P "aboutprose aboutversion" [view! { Strong [format!("Suzatary {}", p.version)] }, built] }
}

fn view((running, released): &Answers) -> Node<Never> {
    view! { Div [version(running), releases::view(released)] }
}
