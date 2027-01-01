//! The fields a todo's forms are made of; what is typed is read at the form's edge, once.

use chrono::NaiveDate;
use components::{
    Case, Date, Days, Field, Heard, Keyed, Said, Typed, Unkeyed, field as field_node,
};
use viewtree::Attr::{AriaLabel, Class, Hidden, Role};
use viewtree::{Node, view};

pub(crate) const LINE: Keyed = Keyed::Line { most: None };

pub(crate) const SEARCH: Keyed = Keyed::Search { most: None };

pub(crate) const SECRET: Keyed = Keyed::Verbatim {
    case: Case::AsTyped,
    most: None,
};

pub(crate) const CODE: Keyed = Keyed::Verbatim {
    case: Case::Capitals,
    most: None,
};

/// A field for a page that cares only for the words: Enter and Escape say `words` again.
pub(crate) fn field<M: Clone + 'static>(
    field: &Field<Keyed>,
    words: &str,
    typed: fn(String) -> M,
) -> Node<M> {
    submits(field, words, typed, None)
}

/// A line that has one action does it on Enter; with none, Enter says the words again, as Escape does.
pub(crate) fn submits<M: Clone + 'static>(
    field: &Field<Keyed>,
    words: &str,
    typed: fn(String) -> M,
    enter: Option<M>,
) -> Node<M> {
    keyed(field, words, typed, enter, None)
}

/// The field takes its Escape from the page, so a page that closes something on Escape names that act here.
fn keyed<M: Clone + 'static>(
    field: &Field<Keyed>,
    words: &str,
    typed: fn(String) -> M,
    enter: Option<M>,
    escape: Option<M>,
) -> Node<M> {
    let words = words.to_owned();
    field_node(field, move |heard| match heard {
        Heard::Typed(Typed(words)) => typed(words),
        Heard::Enter => enter.clone().unwrap_or_else(|| typed(words.clone())),
        Heard::Escape => escape.clone().unwrap_or_else(|| typed(words.clone())),
    })
}

/// A line of words in a row of controls whose one action, if it has one, is `enter`: its label is for a screen reader, its prompt is
/// what a person sees, and it takes the row's slack. `escape` is what the page does on Escape, where it does anything.
pub(crate) fn compact<M: Clone + 'static>(
    id: &str,
    label: &str,
    prompt: &str,
    v: &str,
    typed: fn(String) -> M,
    enter: Option<M>,
    escape: Option<M>,
) -> Node<M> {
    view! { Div "textline" [keyed(&Field::new(id, label, LINE, v).prompt(prompt), v, typed, enter, escape)] }
}

/// The field of a search, named `id`, which `escape` shuts.
pub(crate) fn search<M: Clone + 'static>(
    id: &str,
    label: &str,
    v: &str,
    typed: fn(String) -> M,
    escape: M,
) -> Node<M> {
    keyed(
        &Field::new(id, label, SEARCH, v).prompt(label),
        v,
        typed,
        None,
        Some(escape),
    )
}

/// `day` as the library's fields name it. Every day of ours is one of theirs, so the bound is never lost.
fn bound(day: NaiveDate, days: fn(Date) -> Days) -> Days {
    Date::parse(&day.to_string()).map_or(Days::ANY, days)
}

/// `first` and every day after it.
pub(crate) fn since(first: NaiveDate) -> Days {
    bound(first, Days::since)
}

/// `last` and every day before it.
pub(crate) fn until(last: NaiveDate) -> Days {
    bound(last, Days::until)
}

/// A field for one of `days`, named `id`.
pub(crate) fn day<M: Clone + 'static>(
    id: &str,
    label: &str,
    days: Days,
    v: &str,
    said: &Refusal,
    typed: fn(String) -> M,
) -> Node<M> {
    field_node(
        &Field::new(id, label, Unkeyed::Day(days), v).said(said.said()),
        move |Typed(words)| typed(words),
    )
}

/// A field of Typst source, drawn by the host's editor; a new opening is a new editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Markup {
    /// What is typed.
    pub(crate) text: String,
    opening: String,
    openings: u32,
}

impl Markup {
    #[must_use]
    pub(crate) fn of(text: String) -> Markup {
        Markup {
            opening: text.clone(),
            text,
            openings: 0,
        }
    }

    /// The field opened again on `text`, whatever was typed.
    pub(crate) fn reset(&mut self, text: String) {
        self.opening.clone_from(&text);
        self.text = text;
        self.openings += 1;
    }

    /// The field opened again on what was typed: a host's editor taken off the page lost its words.
    pub(crate) fn reopen(&mut self) {
        self.reset(self.text.clone());
    }

    /// The field, `name` naming it among the page's.
    pub(crate) fn view<M: 'static>(
        &self,
        name: &str,
        label: &str,
        typed: fn(String) -> M,
    ) -> Node<M> {
        let p = crate::part::Part::Editor {
            field: name.to_owned(),
            text: self.opening.clone(),
        };
        let field = crate::part::part(format!("{name}/{}", self.openings), &p);
        let wears = if self.text == self.opening {
            "markupfield"
        } else {
            "markupfield changed"
        };
        view! { Div {Class => wears, Role => "group", AriaLabel => label.to_owned()} @input(typed, |typed, words| typed(words)) [field] }
    }
}

/// The longest repeat a person types, in days: the box keeps twice as many, and takes ten years.
const LONGEST: u32 = 1825;

/// The days of a repeat as a person types them.
pub(crate) fn days(words: &str) -> Result<u32, &'static str> {
    words
        .trim()
        .parse()
        .ok()
        .filter(|days| (1..=LONGEST).contains(days))
        .ok_or("Give the days, from 1 to 1825.")
}

/// A ratio as the whole percent the box takes.
fn whole(r: f64) -> u32 {
    // In [0, 100] by the clamp.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let p = (r.clamp(0.0, 1.0) * 100.0).round() as u32;
    p
}

/// A level as a person types it, a whole percent.
pub(crate) fn percent(words: &str) -> Result<u8, &'static str> {
    words
        .trim()
        .parse()
        .ok()
        .filter(|percent| *percent <= 100)
        .ok_or("Give the level as a whole percent, from 0 to 100.")
}

/// A level as [`percent`] reads it back.
pub(crate) fn as_percent(level: f64) -> String {
    whole(level).to_string()
}

/// What a form says of what it refused, until its next edit.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Refusal(Option<String>);

impl Refusal {
    /// The form is refused, for `words`.
    pub(crate) fn say(&mut self, words: &str) {
        self.0 = Some(words.to_owned());
    }

    /// The form is edited, or sent: what it was refused for is no longer what it holds.
    pub(crate) fn edited(&mut self) {
        self.0 = None;
    }

    /// The words, as a field draws them under itself.
    #[must_use]
    pub(crate) fn said(&self) -> Said {
        self.0.clone().map_or(Said::Quiet, Said::Refused)
    }

    /// The words, drawn once under the controls they are about; nothing, hidden, when there are none.
    #[must_use]
    pub(crate) fn view<M>(&self) -> Node<M> {
        let words = self.0.as_deref();
        view! { P "formrefusal" {Role => "alert", Hidden => words.is_none()} [words.unwrap_or_default()] }
    }
}
