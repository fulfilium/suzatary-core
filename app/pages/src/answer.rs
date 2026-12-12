//! A model's answer as every page draws it: block by block, typst's HTML through the tripwire or
//! the source as text, each with its Copy, and the references it names linked under it.

use std::collections::BTreeMap;

use components::{Disclosure, Fold};
use prodrome_json::{At, Claimed, FromJson, Refused, Unknown, View};
use suzatary_base::reference::mentions;
use suzatary_topics::wire::topics::{BlockDrawing, BlockRow, ProposalRow, Speaker, TurnRow};
use ts_rs::TS;
use viewtree::Attr::{AriaControls, AriaExpanded, AriaLabel, Class, Id, Title, Type};
use viewtree::{Node, view};

use crate::chrome::rich_block;
use crate::named::Names;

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

pub(crate) fn blocks<M: Clone>(
    text: &str,
    blocks: &[BlockRow],
    names: Names<'_>,
    copied: impl Fn(String) -> M,
) -> Node<M> {
    let found = mentions(text);
    view! { Div "turnanswer" [
        blocks.iter().map(|b| view! { Div "answerblockwrap" [
            rich_block(html_of(&b.drawing), &b.source, b.kind),
            (b.drawing == BlockDrawing::Refused).then(|| view! { P "answerrefused" ["This block could not be drawn."] }),
            copy("Copy", "copyblock", copied(b.plain.clone())),
        ] }).collect::<Vec<_>>(),
        (!found.is_empty()).then(|| view! { Div "turnrefs" [found.iter().map(|r| crate::named::link(r, "reflink turnref", names)).collect::<Vec<_>>()] }),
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
pub(crate) fn more<M: Clone>(items: Vec<Node<M>>, menu: Folding<M>, busy: bool) -> Option<Node<M>> {
    (!items.is_empty()).then(|| {
        let fold = if busy { Fold::Open } else { menu.fold };
        view! { Div "turnmore" [
            view! { Button "turnmorebutton tap" {Type => "button", Title => "More", AriaLabel => "More", AriaControls => menu.id.as_str(), AriaExpanded => if fold == Fold::Open { "true" } else { "false" }} @click(menu.flip) ["…"] },
            (fold == Fold::Open).then(|| view! { Div "turnmenu" {Id => menu.id.as_str()} [items] }),
        ] }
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
