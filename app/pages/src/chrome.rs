//! What stands around every page: Back, title, legend, status and body.

use viewtree::Attr::{AriaLabel, Class, Href, Role, Title, Type};
use viewtree::kit::Reading;
use viewtree::node::Child;
use viewtree::{Node, view};

use crate::named::Names;
use crate::part::{Mark, Part, PieKind, PieMotion, Tag, Who, part};
use crate::places::Place;
use crate::span::{Grammar, spans};
use crate::todoparts::Standing;
use crate::zone::{Offset, when_ms};
use prosopon::Behind;

#[must_use]
pub(crate) fn mark<M>(mark: Mark) -> Node<M> {
    part(format!("{mark:?}"), &Part::Mark { mark })
}

/// At most this many head names: every enrolment's signature is a head too, and a sentence of
/// thirty names says nothing.
const HEADS_SHOWN: usize = 3;

/// The live line's heads: each name cut to twelve characters, then how many more there are.
pub(crate) fn heads_shown(heads: &[String]) -> String {
    if heads.is_empty() {
        return "nothing".to_owned();
    }
    let names = heads
        .iter()
        .take(HEADS_SHOWN)
        .map(|name| format!("{}…", suzatary_base::spelling::shorten(name, 12).to_owned()));
    let more = heads.len().checked_sub(HEADS_SHOWN).filter(|n| *n > 0);
    names
        .chain(more.map(|n| format!("{n} more")))
        .collect::<Vec<_>>()
        .join(", ")
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shape {
    Lines,
    Rows,
    Cards,
    Turns,
}

#[derive(Debug, Clone)]
pub(crate) enum Status<M> {
    Waiting,
    Failed {
        e: String,
        retry: M,
    },
    Behind {
        since: String,
        /// `None` while an ask is on its way.
        failed: Option<(String, M)>,
    },
    Quiet,
}

pub(crate) fn status<T, M>(
    r: &Reading<T>,
    behind: Option<&Behind>,
    offsets: &[Offset],
    retry: M,
) -> Status<M> {
    match (r, behind) {
        (Reading::Loading, _) => Status::Waiting,
        (Reading::Error { e }, _) => Status::Failed {
            e: e.clone(),
            retry,
        },
        (Reading::Val { .. }, None) => Status::Quiet,
        (Reading::Val { .. }, Some(b)) => Status::Behind {
            since: when_ms(offsets, b.since),
            failed: b.why.clone().map(|why| (why, retry)),
        },
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Masthead {
    Page,
    /// A destination of the bar's (the briefings), drawn larger.
    Destination,
}

/// How wide a page stands: in the reading column, or across the screen (a list with its pane).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Width {
    Column,
    Wide,
}

#[derive(Debug)]
pub(crate) struct Chrome<M> {
    /// Beside `column`.
    pub(crate) class: &'static str,
    pub(crate) width: Width,
    pub(crate) title: String,
    pub(crate) masthead: Masthead,
    pub(crate) back: Option<(&'static str, M)>,
    /// `""` hides it until there is one.
    pub(crate) legend: Option<String>,
    /// What stands above the status whatever the page read (a search field).
    pub(crate) now: Vec<Node<M>>,
    pub(crate) shape: Shape,
}

pub(crate) fn retry<M>(m: M) -> Node<M> {
    view! { Button "retry" {Type => "button"} @click(m) ["Retry"] }
}

#[must_use]
pub(crate) fn placeholder<M>(shape: Shape) -> Node<M> {
    let bars = |n| (0..n).map(|_| view! { Span "phbar" }).collect::<Vec<_>>();
    let each = |n, class: &'static str, inner| {
        (0..n)
            .map(|_| view! { Span {Class => class} [bars(inner)] })
            .collect::<Vec<_>>()
    };
    let (class, parts) = match shape {
        Shape::Lines => ("placeholder ph-lines", bars(5)),
        Shape::Rows => ("placeholder ph-rows", each(5, "phrow", 2)),
        Shape::Cards => ("placeholder ph-cards", each(3, "phcard", 3)),
        Shape::Turns => ("placeholder ph-turns", each(4, "phturn", 2)),
    };
    view! { Div {Class => class, Role => "status", AriaLabel => "Loading"} [mark(crate::part::Mark::Loadmark), parts] }
}

#[must_use]
pub(crate) fn page<M: Clone>(c: Chrome<M>, status: Status<M>, body: Vec<Node<M>>) -> Node<M> {
    let title = view! { H1 {Class => match c.masthead {
        Masthead::Page => "pagetitle",
        Masthead::Destination => "pagetitle destination",
    }} [c.title.clone()] };
    page_headed(c, title, status, body)
}

/// `page`, its title drawn as `head` (a heading that becomes a field).
#[must_use]
pub(crate) fn page_headed<M: Clone>(
    c: Chrome<M>,
    head: Node<M>,
    status: Status<M>,
    body: Vec<Node<M>>,
) -> Node<M> {
    let waiting = matches!(status, Status::Waiting);
    let said = match status {
        Status::Waiting => Some(view! { Div "pagewait" [placeholder(c.shape)] }),
        Status::Failed { e, retry: m } => {
            Some(view! { Div "problem" [format!("Could not load: {e} "), retry(m)] })
        }
        Status::Behind {
            since,
            failed: None,
        } => Some(view! { Div "legend stale" [format!("As of {since}; asking the box again…")] }),
        Status::Behind {
            since,
            failed: Some((why, m)),
        } => Some(view! { Div "legend stale" [
            format!("Could not refresh: {why}. This is what the tab last read, at {since}. "),
            retry(m),
        ] }),
        Status::Quiet => None,
    };
    let column = format!(
        "{}{}{}",
        match c.width {
            Width::Column => "column ",
            Width::Wide => "",
        },
        c.class,
        if waiting { " pagewaiting" } else { "" }
    );
    let back = c.back.map(
        |(label, m)| view! { Button "back" {Type => "button"} @click(m) [mark(crate::part::Mark::Chevron), label] },
    );
    let legend = c
        .legend
        .map(|l| view! { P "legend" {viewtree::Attr::Hidden => l.is_empty()} [l] });
    // Keyed, so the status line coming and going moves the body and never draws it again.
    let parts = [
        back.map(|n| ("back", n)),
        Some((
            "head",
            view! { Div "pagehead" [head, mark(crate::part::Mark::Rule)] },
        )),
        legend.map(|n| ("legend", n)),
        Some(("now", view! { Div "pagenow" [c.now] })),
        said.map(|n| ("status", n)),
        Some(("body", view! { Div "pagebody" [body] })),
    ];
    view! { Div {Class => column} => parts.into_iter().flatten().map(|(k, n)| (k.to_owned(), n)) }
}

/// `kind` is one of the modifiers `style.css` gives `.chip` (`""`, `ok`, `cat`, `kind`).
#[must_use]
pub(crate) fn chip<M>(label: &str, kind: &str) -> Node<M> {
    let class = if kind.is_empty() {
        "chip".to_owned()
    } else {
        format!("chip {kind}")
    };
    view! { Span {Class => class} [label] }
}

/// A fraction as its whole percent, `0.129` as `13%`.
#[must_use]
pub(crate) fn percent(share: f64) -> String {
    format!("{}%", (share * 100.0).round())
}

/// A fraction to a tenth of a percent, `62.3%` (`site::pct`).
#[must_use]
pub(crate) fn pct(share: f64) -> String {
    format!("{:.1}%", share * 100.0)
}

#[must_use]
pub(crate) fn pie<M>(share: f64, kind: PieKind, motion: PieMotion) -> Node<M> {
    part(
        "pie",
        &Part::Pie {
            share,
            kind,
            motion,
        },
    )
}

/// The one mark of a value, in a gutter of one width so every title starts at one column: a pie
/// and its whole percent in ink, or a word. A loop and a function that does not link carry the
/// Prodrome's sentence on hover, and the second draws a dashed circle in place of a word.
#[must_use]
pub(crate) fn value<M>(s: Standing<'_>, kind: PieKind) -> Node<M> {
    match s {
        Standing::Value(v) => {
            view! { Span "mark" [pie(v, kind, PieMotion::Settles), view! { Span "markpct" [percent(v)] }] }
        }
        Standing::Absent => view! { Span "mark" [chip("unpriced", "")] },
        Standing::NotYet(chain) => {
            view! { Span "mark" {Title => format!("it refers into {}, which this device does not hold yet", crate::listname::said(chain))} [chip("not yet priced", "")] }
        }
        Standing::OnLoop(text) => {
            view! { Span "mark onloop" {Title => text} [chip("on a loop", "")] }
        }
        Standing::Unlinked(why) => {
            view! { Span "mark unlinked" {Role => "img", Title => why, AriaLabel => "no value"} }
        }
    }
}

#[must_use]
pub(crate) fn rich<M>(html: Option<&str>, text: &str, class: &'static str) -> Node<M> {
    let p = Part::Rich {
        html: html.map(str::to_owned),
        text: text.to_owned(),
        class: class.to_owned(),
        kind: None,
    };
    part(class, &p)
}

/// One block of an answer, as `rich` draws it, marked with its kind.
#[must_use]
pub(crate) fn rich_block<M>(
    html: Option<&str>,
    text: &str,
    kind: suzatary_base::answer::Kind,
) -> Node<M> {
    let p = Part::Rich {
        html: html.map(str::to_owned),
        text: text.to_owned(),
        class: "answerblock".to_owned(),
        kind: Some(kind),
    };
    part("answerblock", &p)
}

#[must_use]
pub(crate) fn link<M>(class: &str, to: Place<'_>, words: impl Child<M>) -> Node<M> {
    view! { A {Class => class, Href => to.href()} [words] }
}

#[must_use]
pub(crate) fn empty<M>(said: &str) -> Node<M> {
    view! { P "empty" [said] }
}

#[must_use]
pub(crate) fn callout<M>(title: &str, body: impl Child<M>) -> Node<M> {
    view! { Section "callout" [mark(crate::part::Mark::Outline), view! { H2 "callouttitle" [title] }, body] }
}

#[must_use]
pub(crate) fn counted(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", suzatary_base::spelling::plural(n, one, many))
}

/// Where a press that drops work stands: not asked, asked whether to, or running and not to be pressed again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pressing {
    Idle,
    Asking,
    Running,
}

/// The mark beside a control waiting on the box, shown at once, since the person pressed it.
#[must_use]
pub(crate) fn inline_wait<M>() -> Node<M> {
    view! { Span "placeholder phinline" {Role => "status", AriaLabel => "Waiting"} [mark(crate::part::Mark::Loadmark)] }
}

/// Whether a held value's placeholder in a text becomes the chip a tap reveals, and where from.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Chips<'a> {
    None,
    Mail,
    Conversation(&'a str),
}

/// `who` says whose words these are, and so that their references are linked, reading as what
/// `names` holds of them.
#[must_use]
pub(crate) fn prose<M>(
    tag: Tag,
    class: &str,
    text: &str,
    who: Option<(Who, Names<'_>)>,
    chips: Chips<'_>,
) -> Node<M> {
    let p = Part::Prose {
        tag,
        class: class.to_owned(),
        runs: spans(text, &grammars(who, chips))
            .into_iter()
            .map(|(place, span)| span.run(text, place))
            .collect(),
        conversation: match chips {
            Chips::None | Chips::Mail => None,
            Chips::Conversation(c) => Some(c.to_owned()),
        },
    };
    part(class, &p)
}

/// Held values are read where they become chips, references wherever the words are someone's,
/// and web addresses only in the box's own words.
fn grammars<'a>(who: Option<(Who, Names<'a>)>, chips: Chips<'_>) -> Vec<Grammar<'a>> {
    let held = match chips {
        Chips::None => None,
        Chips::Mail | Chips::Conversation(_) => Some(Grammar::Held),
    };
    let (references, urls) = match who {
        None => (None, None),
        Some((who, names)) => (
            Some(Grammar::References(names)),
            match who {
                Who::Act | Who::Box => Some(Grammar::Urls),
                Who::Person | Who::Model | Who::Verb => None,
            },
        ),
    };
    [held, references, urls].into_iter().flatten().collect()
}

/// Counted by the host, so a clock asks no step of the page.
#[must_use]
pub(crate) fn clock<M>(key: &str, lead: &str, since: i64) -> Node<M> {
    part(
        key,
        &Part::Elapsed {
            lead: lead.to_owned(),
            since,
        },
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::named::Known;
    use crate::span::Span;

    /// A reference is read only where the words are someone's, and a web address only where they
    /// are the box's own.
    #[test]
    fn each_speaker_s_words_are_read_in_their_own_grammars() {
        let text = "see todo:life/x at https://example.test/x and [card ending 4242 · withheld].";
        let known = Known::default();
        let kinds = |who: Option<Who>, chips: Chips<'_>| -> Vec<&'static str> {
            spans(
                text,
                &grammars(who.map(|who| (who, known.names(None))), chips),
            )
            .into_iter()
            .map(|(_, span)| match span {
                Span::Text => "text",
                Span::Held(..) => "held",
                Span::Reference(..) => "reference",
                Span::Url => "url",
            })
            .collect()
        };
        assert_eq!(kinds(None, Chips::None), ["text"]);
        assert_eq!(kinds(None, Chips::Mail), ["text", "held", "text"]);
        assert_eq!(
            kinds(Some(Who::Model), Chips::None),
            ["text", "reference", "text"]
        );
        assert_eq!(
            kinds(Some(Who::Box), Chips::Conversation("c")),
            ["text", "reference", "text", "url", "text", "held", "text"]
        );
    }
}
