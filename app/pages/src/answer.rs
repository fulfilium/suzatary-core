//! A model's answer as every page draws it: block by block, typst's HTML through the tripwire or
//! the source as text, each with its Copy, and each reference in it a link that reads as its name.

use std::collections::BTreeMap;

use components::{Disclosure, Fold, Shows};
use prodrome_json::{At, Claimed, FromJson, Refused, Unknown, View};
use suzatary_topics::wire::topics::{BlockDrawing, BlockRow, ProposalRow, Speaker, TurnRow};
use ts_rs::TS;
use viewtree::Attr::{Class, Title, Type};
use viewtree::{Node, view};

use crate::chrome::{Chips, prose};
use crate::named::Names;
use crate::part::{Part, Tag, part};
use crate::worded::Worded;

/// The HTML a block is drawn as, if it has any.
fn html_of(drawing: &BlockDrawing) -> Option<&str> {
    match drawing {
        BlockDrawing::Html { html } => Some(html),
        BlockDrawing::Source | BlockDrawing::Refused => None,
    }
}

/// Copies words or Typst, never markup.
pub(crate) fn copy<M: Clone>(label: &str, class: &'static str, m: M) -> Node<M> {
    view! { Button {Type => "button", Class => class, Title => format!("{label} to the clipboard")} @click(m) [label] }
}

/// One block's words, as the host draws them.
pub(crate) fn block<M>(words: Worded) -> Node<M> {
    part("answerblock", &Part::Answer { words })
}

/// The words of a block the box has answered for.
fn worded(b: &BlockRow, names: Names<'_>) -> Worded {
    match html_of(&b.drawing) {
        Some(html) => Worded::drawn(&b.source, html, names),
        None => Worded::source(&b.source, names),
    }
}

/// A block, then a chip for each held value it names; a block that is nothing else is its chips.
fn chipped<M>(b: &BlockRow, names: Names<'_>, chips: Chips<'_>) -> Vec<Node<M>> {
    let held = chips.held(&b.source);
    let rest = held
        .iter()
        .fold(b.source.clone(), |rest, chip| rest.replacen(chip, "", 1));
    let drawn = (held.is_empty() || !rest.trim().is_empty()).then(|| block(worded(b, names)));
    let chips =
        (!held.is_empty()).then(|| prose(Tag::Div, "answerheld", &held.join(" "), None, chips));
    drawn.into_iter().chain(chips).collect()
}

pub(crate) fn blocks<M: Clone>(
    blocks: &[BlockRow],
    names: Names<'_>,
    chips: Chips<'_>,
    copied: impl Fn(String) -> M,
) -> Node<M> {
    view! { Div "turnanswer" [
        blocks.iter().map(|b| view! { Div "answerblockwrap" [
            chipped(b, names, chips),
            (b.drawing == BlockDrawing::Refused).then(|| view! { P "answerrefused" ["This block could not be drawn."] }),
            copy("Copy", "copyblock", copied(b.plain.clone())),
        ] }).collect::<Vec<_>>(),
    ] }
}

/// The bytes of the words a turn draws: a model's blocks as typst's HTML or their source,
/// anything else as its text. What bounds a slice (`slices::WORDS`).
#[must_use]
pub(crate) fn words(t: &TurnRow) -> usize {
    match &t.who {
        Speaker::Model { blocks } if !blocks.is_empty() => blocks
            .iter()
            .map(|b| html_of(&b.drawing).map_or(b.source.len(), str::len))
            .sum(),
        Speaker::Model { .. }
        | Speaker::Person { .. }
        | Speaker::Verb { .. }
        | Speaker::Act { .. }
        | Speaker::Box { .. } => t.text.len(),
    }
}

/// What Copy copies.
#[must_use]
pub(crate) fn plain(blocks: &[BlockRow]) -> String {
    blocks
        .iter()
        .map(|b| b.plain.as_str())
        .collect::<Vec<_>>()
        .join("\n\n")
}

/// A fold of an answer as its page keeps it: where it stands, and what a press on it says.
pub(crate) struct Folding<M> {
    /// The id of the region the fold holds, unique on the page.
    pub(crate) id: String,
    pub(crate) fold: Fold,
    pub(crate) flip: M,
}

/// The answer's copies, and its whole source behind a fold, for the menu under it.
pub(crate) fn copies<M: Clone + 'static>(
    text: &str,
    blocks: &[BlockRow],
    copied: impl Fn(String) -> M,
    source: Folding<M>,
) -> Vec<Node<M>> {
    vec![
        copy("Copy", "copyanswer", copied(plain(blocks))),
        copy("Copy Typst", "copyanswer", copied(text.to_owned())),
        view! { Div "turnsource" [
            Disclosure::new("Show as text", source.fold, source.id)
                .drawn("", source.flip, || vec![view! { Div "turntext" [text] }]),
        ] },
    ]
}

/// The rarely used controls behind one "…": nothing when there are none. `menu.fold` is what the
/// page says; a menu with a control mid-act stays open, whatever it says.
#[must_use]
pub(crate) fn more<M: Clone + 'static>(
    items: Vec<Node<M>>,
    menu: Folding<M>,
    busy: bool,
) -> Option<Node<M>> {
    (!items.is_empty()).then(|| {
        let fold = if busy { Fold::Open } else { menu.fold };
        Disclosure::new(
            Shows::drawn("More", vec![viewtree::node::text("…")]),
            fold,
            menu.id,
        )
        .drawn("turnmore", menu.flip, || items)
    })
}
/// A reading as the host dressed it with what only the box says (`web/src/chat/dressed.ts`): each
/// model block's HTML by its source and each proposal's row by its index; the rest stays as read.
#[derive(Debug, Clone, TS)]
pub(crate) struct Dressed<T> {
    pub(crate) read: T,
    pub(crate) html: BTreeMap<String, BlockDrawing>,
    pub(crate) drawn: Vec<ProposalRow>,
}

impl<T: FromJson> FromJson for Dressed<T> {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        let object = at.object()?;
        let mut slots = [None; 3];
        object.slots(
            &["read", "html", "drawn"],
            &mut slots,
            Unknown::Pass,
            View::Whole(Claimed::Empty),
        )?;
        let [read, html, drawn] = slots;
        Ok(Dressed {
            read: object.get(read, "read")?,
            html: object.get(html, "html")?,
            drawn: object.get(drawn, "drawn")?,
        })
    }
}

pub(crate) trait Dressable {
    fn turns(&mut self) -> impl Iterator<Item = &mut TurnRow>;
    fn proposals(&mut self) -> impl Iterator<Item = &mut ProposalRow>;
}

impl<T: Dressable> Dressed<T> {
    /// The reading with its blocks' HTML and its proposals' rows in place.
    pub(crate) fn worn(self) -> T {
        let Dressed {
            mut read,
            html,
            drawn,
        } = self;
        for t in read.turns() {
            match &mut t.who {
                Speaker::Model { blocks } => {
                    for b in blocks {
                        if let Some(h) = html.get(&b.source) {
                            b.drawing = h.clone();
                        }
                    }
                }
                Speaker::Person { .. }
                | Speaker::Verb { .. }
                | Speaker::Act { .. }
                | Speaker::Box { .. } => {}
            }
        }
        let mut drawn: BTreeMap<usize, ProposalRow> =
            drawn.into_iter().map(|p| (p.index, p)).collect();
        for p in read.proposals() {
            if let Some(row) = drawn.remove(&p.index) {
                *p = row;
            }
        }
        read
    }
}

/// A dressed reading as a page holds it: worn once, as it is read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Worn<T>(pub(crate) Box<T>);

impl<T: Dressable + FromJson> FromJson for Worn<T> {
    fn read(at: At<'_>) -> Result<Self, Refused> {
        Dressed::<T>::read(at).map(|dressed| Worn(Box::new(dressed.worn())))
    }
}
