//! The fields a todo's forms are made of; what is typed is read at the form's edge, once.

use chrono::NaiveDate;
use components::{
    Case, Chosen, Date, Field, Go, Heard, Kind as Takes, Said, Typed, choice, field as field_node,
};
use suzatary_record::todo::{Cycle, Price};
use viewtree::Attr::{AriaLabel, AriaPressed, Class, Hidden, Max, Min, Role, Step, Type, Value};
use viewtree::{Node, view};

use crate::chrome::{pct, pie};
use crate::part::{PieKind, PieMotion};

pub(crate) const LINE: Takes = Takes::Line { most: None };

pub(crate) const SEARCH: Takes = Takes::Search { most: None };

pub(crate) const SECRET: Takes = Takes::Verbatim {
    case: Case::AsTyped,
    most: None,
};

pub(crate) const CODE: Takes = Takes::Verbatim {
    case: Case::Capitals,
    most: None,
};

/// A field, with all that a person does in it given to `heard`.
pub(crate) fn heard<M: 'static>(field: &Field, heard: impl Fn(Heard) -> M + 'static) -> Node<M> {
    field_node(field, heard)
}

/// A field for a page that cares only for the words: Enter and Escape say `words` again.
pub(crate) fn field<M: Clone + 'static>(
    field: &Field,
    words: &str,
    typed: fn(String) -> M,
) -> Node<M> {
    submits(field, words, typed, None)
}

/// A line that has one action does it on Enter; with none, Enter says the words again, as Escape does.
pub(crate) fn submits<M: Clone + 'static>(
    field: &Field,
    words: &str,
    typed: fn(String) -> M,
    enter: Option<M>,
) -> Node<M> {
    let words = words.to_owned();
    field_node(field, move |heard| match heard {
        Heard::Typed(Typed(words)) => typed(words),
        Heard::Enter => enter.clone().unwrap_or_else(|| typed(words.clone())),
        Heard::Escape => typed(words.clone()),
    })
}

/// A line of words in a row of controls whose one action, if it has one, is `enter`: its label is for a screen reader, its prompt is
/// what a person sees, and it takes the row's slack.
pub(crate) fn compact<M: Clone + 'static>(
    id: &str,
    label: &str,
    prompt: &str,
    v: &str,
    typed: fn(String) -> M,
    enter: Option<M>,
) -> Node<M> {
    view! { Div "textline" [submits(&Field::new(id, label, LINE, v).prompt(prompt), v, typed, enter)] }
}

/// The field of a search, named `id`.
pub(crate) fn search<M: Clone + 'static>(
    id: &str,
    label: &str,
    v: &str,
    typed: fn(String) -> M,
) -> Node<M> {
    submits(
        &Field::new(id, label, SEARCH, v).prompt(label),
        v,
        typed,
        None,
    )
}

/// A day's field, named `id`, from the first day to the last where they are given.
pub(crate) fn day<M: Clone + 'static>(
    id: &str,
    label: &str,
    (first, last): (Option<NaiveDate>, Option<NaiveDate>),
    v: &str,
    said: &Refusal,
    typed: fn(String) -> M,
    enter: M,
) -> Node<M> {
    let date = |day: Option<NaiveDate>| day.and_then(|d| Date::parse(&d.to_string()));
    let (min, max) = (date(first), date(last));
    submits(
        &Field::new(id, label, Takes::Day { min, max }, v).said(said.said()),
        v,
        typed,
        Some(enter),
    )
}

/// A choice among chips: tapping the lit one clears it.
pub(crate) fn chips<M: Clone>(
    prompt: &str,
    options: &[String],
    v: &str,
    chose: impl Fn(String) -> M,
) -> Node<M> {
    let class = if v.is_empty() {
        "chipfield unchosen"
    } else {
        "chipfield"
    };
    let chip = |o: &String| {
        let on = o == v;
        let next = if on { String::new() } else { o.clone() };
        view! { Button {Type => "button", Class => if on { "chipbtn on" } else { "chipbtn" }, AriaPressed => if on { "true" } else { "false" }} @click(chose(next)) [o.as_str()] }
    };
    view! { Div {Class => class} [
        view! { P "chipprompt" {Hidden => !v.is_empty()} [prompt] },
        view! { Div "chiprow" {Role => "group", AriaLabel => prompt.to_owned()} [options.iter().map(chip).collect::<Vec<_>>()] },
    ] }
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
        view! { Div {Class => wears, Role => "group", AriaLabel => label.to_owned()} @input(typed) [field] }
    }
}

/// A todo's cycle as typed: only its own kind's fields, read when the form is sent.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) enum Pricing {
    /// No cycle: the situations the todo moves price it.
    #[default]
    Absent,
    /// A cycle restarting at each pass.
    Recur(Cycling),
    /// A cycle on the calendar.
    Periodic(Cycling),
}

/// A cycle as typed: how many days it runs, and its two ends as ratios.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Cycling {
    pub(crate) days: String,
    /// Just after a pass.
    pub(crate) from: f64,
    /// Where it settles.
    pub(crate) to: f64,
}

#[derive(Debug, Clone)]
pub enum PriceMsg {
    Kind(Kind),
    Days(String),
    From(String),
    To(String),
}

/// The kinds of cycle, as the picker names them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Absent,
    Recur,
    Periodic,
}

const KINDS: [(Kind, &str); 3] = [
    (Kind::Absent, "None"),
    (Kind::Recur, "After a pass"),
    (Kind::Periodic, "On the calendar"),
];

fn default_cycle() -> Cycling {
    Cycling {
        days: "30".to_owned(),
        from: 0.7,
        to: 0.3,
    }
}

fn ratio(typed: &str) -> Option<f64> {
    typed
        .parse::<f64>()
        .ok()
        .map(|p| (p / 100.0).clamp(0.0, 1.0))
}

/// A ratio as the whole percent the box takes.
fn whole(r: f64) -> u32 {
    // In [0, 100] by the clamp.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let p = (r.clamp(0.0, 1.0) * 100.0).round() as u32;
    p
}

impl Pricing {
    /// A todo with a cycle opens with it.
    #[must_use]
    pub(crate) fn of(cycle: Option<(Kind, Cycle)>) -> Pricing {
        let typed = |c: Cycle| Cycling {
            days: c.days.to_string(),
            from: f64::from(c.from_percent) / 100.0,
            to: f64::from(c.to_percent) / 100.0,
        };
        match cycle {
            Some((Kind::Recur, c)) => Pricing::Recur(typed(c)),
            Some((Kind::Periodic, c)) => Pricing::Periodic(typed(c)),
            Some((Kind::Absent, _)) | None => Pricing::Absent,
        }
    }

    fn kind(&self) -> Kind {
        match self {
            Pricing::Absent => Kind::Absent,
            Pricing::Recur(_) => Kind::Recur,
            Pricing::Periodic(_) => Kind::Periodic,
        }
    }

    fn cycle(&self) -> Cycling {
        match self {
            Pricing::Recur(c) | Pricing::Periodic(c) => c.clone(),
            Pricing::Absent => default_cycle(),
        }
    }

    pub(crate) fn update(&mut self, m: PriceMsg) {
        let cycled = |p: &Pricing, f: &dyn Fn(&mut Cycling)| {
            let mut c = p.cycle();
            f(&mut c);
            match p {
                Pricing::Periodic(_) => Pricing::Periodic(c),
                Pricing::Recur(_) | Pricing::Absent => Pricing::Recur(c),
            }
        };
        let next = match (m, &*self) {
            (PriceMsg::Kind(k), p) if k == p.kind() => return,
            // The two cycling kinds share a cycle.
            (PriceMsg::Kind(Kind::Absent), _) => Pricing::Absent,
            (PriceMsg::Kind(Kind::Recur), p) => Pricing::Recur(p.cycle()),
            (PriceMsg::Kind(Kind::Periodic), p) => Pricing::Periodic(p.cycle()),
            (PriceMsg::Days(days), p @ (Pricing::Recur(_) | Pricing::Periodic(_))) => {
                cycled(p, &|c| c.days.clone_from(&days))
            }
            (PriceMsg::From(v), p @ (Pricing::Recur(_) | Pricing::Periodic(_))) => {
                cycled(p, &|c| c.from = ratio(&v).unwrap_or(c.from))
            }
            (PriceMsg::To(v), p @ (Pricing::Recur(_) | Pricing::Periodic(_))) => {
                cycled(p, &|c| c.to = ratio(&v).unwrap_or(c.to))
            }
            // A field of a kind not shown moves nothing.
            (PriceMsg::Days(_) | PriceMsg::From(_) | PriceMsg::To(_), Pricing::Absent) => return,
        };
        *self = next;
    }

    /// The cycle the box takes, none where there is none, or what to say about it.
    ///
    /// # Errors
    /// A cycle's days out of range.
    pub(crate) fn read(&self) -> Result<Option<Price>, &'static str> {
        match self {
            Pricing::Absent => Ok(None),
            Pricing::Recur(c) | Pricing::Periodic(c) => {
                let days = c
                    .days
                    .parse::<u32>()
                    .ok()
                    .filter(|d| (1..=3650).contains(d))
                    .ok_or("The cycle runs 1 to 3650 days.")?;
                let cycle = Cycle {
                    days,
                    from_percent: whole(c.from),
                    to_percent: whole(c.to),
                };
                Ok(Some(match self {
                    Pricing::Periodic(_) => Price::Periodic(cycle),
                    Pricing::Recur(_) | Pricing::Absent => Price::Recur(cycle),
                }))
            }
        }
    }

    #[must_use]
    pub(crate) fn view(&self) -> Node<PriceMsg> {
        let kinds = choice(
            "how this todo cycles",
            &Chosen::Required(self.kind()),
            KINDS.map(|(k, label)| (k, label.into())),
            |k| Go::Act(PriceMsg::Kind(*k)),
        );
        let range = |label: &str, v: f64, f: fn(String) -> PriceMsg| {
            view! { Input {Type => "range", Class => "draftrange", Min => "0", Max => "100", Step => "1", AriaLabel => label.to_owned(), Value => whole(v).to_string()} @input(f) }
        };
        let share = |v: f64| view! { Span "draftpct" [pie(v, PieKind::Judgement, PieMotion::Follows), pct(v)] };
        let meta = |s: &str| view! { Span "meta" [s] };
        let days = |label: &str, max: &str, v: &str, f: fn(String) -> PriceMsg| {
            view! { Input {Type => "number", Class => "draftfield draftdays", Min => "1", Max => max.to_owned(), Step => "1", AriaLabel => label.to_owned(), Value => v.to_owned()} @input(f) }
        };
        let rows = match self {
            Pricing::Absent => None,
            Pricing::Recur(c) | Pricing::Periodic(c) => Some(view! { Div "cyclefields" [
                view! { Div "draftrow" [days("how many days the cycle runs", "3650", &c.days, PriceMsg::Days), meta("days")] },
                view! { Div "draftrow" [range("fulfillment just after a pass", c.from, PriceMsg::From), share(c.from), meta("just after a pass")] },
                view! { Div "draftrow" [range("fulfillment the cycle settles at", c.to, PriceMsg::To), share(c.to), meta("where it settles")] },
            ] }),
        };
        view! { Div "pricefields" [
            kinds,
            rows,
        ] }
    }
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

/// What a form says of what it refused: its words stand under the form until the next edit of it.
///
/// A form holds one of these and draws it once, with `view` under the controls or with `said` under the field the
/// words are about; `edited` is the form's next edit.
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
