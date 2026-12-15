//! A week of the owner's calendars, drawn by Typst on the box; every title is a stranger's words.

use prodrome_json::FromJson;
use suzatary_api::wire::CalendarPayload;
use ts_rs::TS;
use viewtree::{Node, view};

use crate::chrome::{link, rich};
use crate::named::Names;
use crate::places::{Place, Question};
use crate::reading::{FOLDS, Folded, Msg, View};
use crate::zone::{Offset, shift};
use components::Folds;
use prosopon::answered;
use viewtree::Answer;

/// The router resolves `""` to today.
#[derive(Debug, Clone, FromJson, TS)]
#[ts(rename = "CalendarAt")]
pub struct At {
    /// `YYYY-MM-DD`.
    pub from: String,
}

#[derive(Debug, Clone)]
pub enum Calendar {}

impl View for Calendar {
    type At = At;
    type Of = CalendarPayload;
    const CLASS: &'static str = "calendarpage";

    fn path(a: &At) -> String {
        Question::Calendar(&a.from).path()
    }

    fn read(a: Answer) -> Result<CalendarPayload, String> {
        answered(a)
    }

    fn title(_: &At, _: Option<&CalendarPayload>) -> String {
        "Calendar".to_owned()
    }

    fn legend(_: &At, _: &[Offset], p: Option<&CalendarPayload>) -> Option<String> {
        p.map(|p| {
            format!(
                "{} days from {}: the calendars at their last sync.",
                p.days, p.from
            )
        })
    }

    fn body(
        _: &At,
        _: &[Offset],
        _: Names<'_>,
        p: &CalendarPayload,
        _: &Folds<Folded, FOLDS>,
    ) -> Vec<Node<Msg>> {
        let week = |n| {
            link(
                "",
                Place::Calendar(&shift(&p.from, n)),
                if n < 0 { "Previous week" } else { "Next week" },
            )
        };
        vec![
            view! { P "calendarsteps" [week(-7), " · ", link("", Place::Calendar(""), "Today"), " · ", week(7)] },
            rich(p.rich.as_deref(), &p.text, "calendarweek"),
        ]
    }
}
