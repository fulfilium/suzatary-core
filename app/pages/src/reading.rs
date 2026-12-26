//! A page that is a view of one held question and has no acts of its own; `One` is the program
//! of any `View`.

use std::marker::PhantomData;

use components::{Fold, Folds};

use prodrome_json::FromMembers;
use suzatary_base::reference::Reference;
use viewtree::kit::Reading;
use viewtree::{Node, Program};

use crate::chrome::{self, Chrome, Masthead, Shape};
use crate::named::{Known, Names};
use crate::places::Place;
use crate::runtime::{self, Context, Effect, Input, Listening, Opened};
use crate::zone::Offset;
use prosopon::{Behind, Slot, hold};
use viewtree::Answer;

pub trait View {
    type At: std::fmt::Debug + Clone + FromMembers;
    type Of: std::fmt::Debug + Clone;
    const CLASS: &'static str;
    const SHAPE: Shape = Shape::Rows;
    const MASTHEAD: Masthead = Masthead::Page;
    fn path(f: &Self::At) -> String;
    /// Back's label, and where it goes when the tab has nothing to go back to.
    #[must_use]
    fn back(_: &Self::At) -> Option<(&'static str, Place<'_>)> {
        None
    }
    /// A refusal is a failure unless the page says otherwise.
    fn read(a: Answer) -> Result<Self::Of, String>;
    fn title(f: &Self::At, v: Option<&Self::Of>) -> String;
    #[must_use]
    fn legend(_: &Self::At, _: &[Offset], _: Option<&Self::Of>) -> Option<String> {
        None
    }
    fn body(
        f: &Self::At,
        offsets: &[Offset],
        names: Names<'_>,
        v: &Self::Of,
        folds: &Folds<Folded, FOLDS>,
    ) -> Vec<Node<Msg>>;
    /// What `body` names in words.
    #[must_use]
    fn mentions(_: &Self::Of) -> Vec<Reference> {
        Vec::new()
    }
    /// The subjects this page has read, kept for pages that name them.
    #[must_use]
    fn subjects(_: &Self::Of) -> Vec<(Reference, String)> {
        Vec::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Ask {
    Reread,
}

viewtree::kinded!(Ask: Reread);

#[derive(Debug, Clone, PartialEq, PartialOrd, Ord, Eq)]
pub enum Hold {
    Page,
    Titles,
    Subject(String),
}

viewtree::kinded!(Hold: Page, Titles, Subject);

#[derive(Debug)]
pub struct Model<V: View> {
    context: Context,
    at: V::At,
    reading: Reading<V::Of>,
    behind: Option<Behind>,
    known: Known,
    folds: Folds<Folded, FOLDS>,
}

/// Cloned by hand: a derive would ask `V: Clone`, and a view is only ever a marker.
impl<V: View> Clone for Model<V> {
    fn clone(&self) -> Self {
        Self {
            context: self.context.clone(),
            at: self.at.clone(),
            reading: self.reading.clone(),
            behind: self.behind.clone(),
            known: self.known.clone(),
            folds: self.folds.clone(),
        }
    }
}

/// What a fold of a view page is about: the saved briefing's source, the answer's "…" menu and its
/// source as text, or a message of a thread by its id.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Folded {
    Source,
    More,
    AsText,
    Message(String),
}

/// How many folds a view page keeps.
pub(crate) const FOLDS: usize = 64;

#[derive(Debug, Clone)]
pub enum Msg {
    Host(Box<Input<Hold, Ask>>),
    Back,
    Retry,
    Copy(String),
    Fold(Folded, Fold),
}

#[derive(Debug)]
pub struct One<V>(PhantomData<V>);

impl<V: View> Program for One<V> {
    type Model = Model<V>;
    type Msg = Msg;
    type Effect = Effect<Ask>;
    type Flags = Opened<V::At>;
    type Slot = Slot<Hold, Ask>;
    type Sub = runtime::Sub;

    fn init(Opened { context, at }: Opened<V::At>) -> (Model<V>, Vec<Self::Effect>) {
        let m = Model {
            context,
            at,
            reading: Reading::Loading,
            behind: None,
            known: Known::default(),
            folds: Folds::new(),
        };
        (m, Vec::new())
    }

    crate::runtime::holds_input!();

    fn subscriptions(m: &Model<V>) -> Listening<Hold, Ask> {
        let mentions = match &m.reading {
            Reading::Val { v } => V::mentions(v),
            Reading::Loading | Reading::Error { .. } => Vec::new(),
        };
        [hold(Hold::Page, V::path(&m.at))]
            .into_iter()
            .chain(Known::listening(&mentions, Hold::Titles, Hold::Subject))
            .collect()
    }

    fn update(m: &mut Model<V>, msg: Msg) -> Vec<Self::Effect> {
        match msg {
            Msg::Host(input) => match *input {
                Input::Context(c) => m.context = c,
                Input::Held {
                    ask: Hold::Page,
                    reading,
                    behind,
                    ..
                } => {
                    m.reading = match reading {
                        Reading::Loading => Reading::Loading,
                        Reading::Error { e } => Reading::Error { e },
                        Reading::Val { v } => match V::read(v) {
                            Ok(v) => Reading::Val { v },
                            Err(e) => Reading::Error { e },
                        },
                    };
                    m.behind = behind;
                    return match &m.reading {
                        Reading::Val { v } => V::subjects(v)
                            .iter()
                            .map(|(r, subject)| crate::named::keep_subject(r, subject))
                            .collect(),
                        Reading::Loading | Reading::Error { .. } => Vec::new(),
                    };
                }
                Input::Held {
                    ask: Hold::Titles,
                    reading,
                    ..
                } => m.known.hear_titles(reading),
                Input::Held {
                    ask: Hold::Subject(of),
                    reading,
                    ..
                } => m.known.hear_subject(&of, reading),
                Input::Moved { .. }
                | Input::Kept { .. }
                | Input::Answered {
                    ask: Ask::Reread, ..
                } => {}
                Input::Changed { ask, .. }
                | Input::Heard { ask, .. }
                | Input::Opened { ask }
                | Input::Lost { ask } => match ask {},
            },
            Msg::Back => {
                return V::back(&m.at)
                    .map(|(_, to)| Effect::Back {
                        fallback: to.href(),
                    })
                    .into_iter()
                    .collect();
            }
            Msg::Retry => {
                return vec![Effect::Again {
                    ask: Ask::Reread,
                    path: V::path(&m.at),
                }];
            }
            Msg::Copy(text) => return vec![Effect::Copy { text }],
            Msg::Fold(fold, to) => {
                m.folds.set(fold, to).ok();
            }
        }
        Vec::new()
    }

    fn view(m: &Model<V>) -> Node<Msg> {
        let f = &m.at;
        let held = match &m.reading {
            Reading::Val { v } => Some(v),
            Reading::Loading | Reading::Error { .. } => None,
        };
        let offsets = &m.context.offsets;
        let c = Chrome {
            class: V::CLASS,
            title: V::title(f, held),
            masthead: V::MASTHEAD,
            width: crate::chrome::Width::Column,
            back: V::back(f).map(|(label, _)| (label, Msg::Back)),
            legend: V::legend(f, offsets, held),
            now: Vec::new(),
            shape: V::SHAPE,
        };
        let status = chrome::status(&m.reading, m.behind.as_ref(), offsets, Msg::Retry);
        chrome::page(
            c,
            status,
            held.map(|v| V::body(f, offsets, m.known.names(None), v, &m.folds))
                .unwrap_or_default(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::briefing::{At, Briefing, TODAY};
    use crate::runtime::{Keys, Local, Nameable};
    use viewtree::Runtime;
    use viewtree::{Answer, Text};

    fn held(ask: Hold, body: &serde_json::Value) -> Msg {
        Msg::Host(Box::new(Input::Held {
            whose: viewtree::Whose::Outside,
            at: None,
            ask,
            reading: Reading::Val {
                v: Answer::Done {
                    body: Text::printed(body),
                },
            },
            behind: None,
        }))
    }

    /// A brief that names a mail asks the tab for that mail's subject alone, and reads as it once
    /// the tab has it.
    #[test]
    fn a_brief_asks_for_the_subject_of_the_mail_it_names_and_reads_as_it() {
        let context = Context::writer(Keys::Touch);
        let (mut rt, _) = Runtime::<One<Briefing>>::start(Opened {
            context,
            at: At {
                date: TODAY.to_owned(),
            },
        });
        let brief = serde_json::json!({"date": "2026-11-28", "day": {"kind": "brief",
            "conversation": "c", "turn": 1, "text": "see mail:0a1b2c3d", "blocks": [
                {"source": "see mail:0a1b2c3d", "plain": "see mail:0a1b2c3d", "kind": "prose",
                    "drawing": {"is": "html", "html": "<p>see mail:0a1b2c3d</p>"}}]}});
        rt.send(held(Hold::Page, &brief));
        let named = "mail:0a1b2c3d".to_owned();
        let watching = rt.active().get(&Slot::Held(Hold::Subject(named.clone())));
        assert!(
            matches!(watching, Some(runtime::Sub::Watch { local: Local::Named { key, what: Nameable::Mail { hash } } }) if key == "subject/mail:0a1b2c3d" && hash == "0a1b2c3d"),
            "{watching:?}"
        );
        assert!(rt.active().get(&Slot::Held(Hold::Titles)).is_none());
        rt.send(held(
            Hold::Subject(named),
            &serde_json::json!("<b>Hello</b>"),
        ));
        let drawn = format!("{:?}", <One<Briefing> as Program>::view(rt.model()));
        assert!(drawn.contains("<b>Hello</b>"), "{drawn}");
        assert!(drawn.contains("/mail/0a1b2c3d"), "{drawn}");
    }
}
