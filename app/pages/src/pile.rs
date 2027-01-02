//! The items a person settled on a page: the one place a store's standing becomes what the person
//! sees, and the pile that draws them.

use std::collections::{BTreeMap, BTreeSet};

use components::{Count, Disclosure, Fold, Label, Title, item, rows};
use suzatary_todo::wire::todo::Entry;
use viewtree::Attr::Data;
use viewtree::gap::Mark;
use viewtree::{Node, view};

use crate::chrome;
use crate::held::{Folded, Refused, Standing, Unsent, Unsents};
use crate::runtime::{Kept, pressed};
use crate::todoparts::{Acting, Asked, Goes, Undone, Verb, is_open};
use crate::zone::{self, Offset};
use prosopon::answered;
use viewtree::Answer;

/// How far an item a person settled has got. Instants are milliseconds since the epoch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Way {
    /// Kept on the device, where Undo still drops it: nothing has left. `at` orders the held items.
    Held { at: i64 },
    /// Not known taken: the list names it unsent, or no row shows it yet.
    Going,
    /// The box took it, at `at`.
    Done { at: i64 },
}

impl Way {
    /// Held items stand first, then those on their way, then the ones the box took, the newest first.
    pub(crate) fn rank(self) -> (u8, std::cmp::Reverse<i64>) {
        match self {
            Way::Held { at } => (0, std::cmp::Reverse(at)),
            Way::Going => (1, std::cmp::Reverse(0)),
            Way::Done { at } => (2, std::cmp::Reverse(at)),
        }
    }
}

/// Why an item is back in the open list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Why {
    /// The box's door said no, in its words.
    Refused(String),
    /// The device could not make the object, in its words.
    Unmade(String),
}

/// Where an item is drawn: in the pile with its way, or back in the open list with why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Placed {
    Pile(Way),
    Back(Why),
}

/// What a store says of an item the person settled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Stands {
    /// A write the device holds and the box has not taken.
    Unsettled(Standing),
    /// The device keeps an answer, and Undo drops it. `at` orders the held items.
    Held { at: i64 },
    /// The box took it, at `at`.
    Taken { at: i64 },
}

impl Placed {
    /// The one map from a store's standing to what the person sees.
    #[must_use]
    pub(crate) fn of(stands: Stands) -> Placed {
        match stands {
            Stands::Held { at } => Placed::Pile(Way::Held { at }),
            Stands::Unsettled(
                Standing::Sending
                | Standing::AwaitingTrust
                | Standing::Kept {}
                | Standing::AwaitingCopy {},
            ) => Placed::Pile(Way::Going),
            Stands::Unsettled(Standing::Refused { why }) => Placed::Back(Why::Refused(why)),
            Stands::Unsettled(Standing::Unmade {}) => {
                Placed::Back(Why::Unmade("this device could not write it yet".to_owned()))
            }
            Stands::Unsettled(Standing::Unwritable { why, .. }) => Placed::Back(Why::Unmade(
                format!("this device could not write it: {why}"),
            )),
            Stands::Taken { at } => Placed::Pile(Way::Done { at }),
        }
    }
}

/// The way back from a settled item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Undo<M> {
    /// Its button sends this.
    Sends(M),
    /// None now, on a page whose rows can have one: the button keeps its place, unseen, so a title wraps the same.
    Closed,
    /// Nothing to take back.
    Never,
}

/// One item of the pile.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Item<M> {
    pub(crate) key: String,
    pub(crate) title: String,
    /// What a taken item says before its time: `Done`, `Cancelled`, `Did it`.
    pub(crate) said: &'static str,
    /// Whose it is, where the page mixes several: a chain or an asker.
    pub(crate) source: Option<String>,
    pub(crate) way: Way,
    pub(crate) undo: Undo<M>,
}

impl<M: Clone + 'static> Item<M> {
    fn drawn(&self, offsets: &[Offset]) -> Node<M> {
        let way = match self.way {
            Way::Held { .. } => "sends in a moment".to_owned(),
            Way::Going => "on its way".to_owned(),
            Way::Done { at } => format!("{} {}", self.said, zone::clock_ms(offsets, at)),
        };
        // The fact that changes stands last, so nothing moves along the line after it.
        let facts = self.source.iter().cloned().chain([way]);
        let row = item(Title::new(self.title.clone()).facts(facts));
        let row = match &self.undo {
            Undo::Sends(undo) => row.press("Undo", undo.clone()),
            Undo::Closed => row.spent("Undo"),
            Undo::Never => row,
        };
        let mut drawn = row.draw(Mark::Quiet);
        if let Node::Element(row) = &mut drawn {
            row.attrs.push((Data("pile"), self.key.clone()));
        }
        drawn
    }
}

/// The pile: a closed header with the count, and the items under it when it is open. `flip` is
/// what pressing the header says. None while nothing is settled.
#[must_use]
pub(crate) fn drawn<M: Clone + 'static>(
    offsets: &[Offset],
    items: &[Item<M>],
    noun: (&str, &str),
    fold: Fold,
    flip: M,
) -> Option<Node<M>> {
    (!items.is_empty()).then(|| {
        let label = Label::counted(
            "Settled today",
            Count {
                shown: items.len().to_string(),
                said: chrome::counted(items.len(), noun.0, noun.1),
            },
        );
        let body = || {
            let drawn = items.iter().map(|i| (i.key.clone(), i.drawn(offsets)));
            vec![view! { Div "settledbody" [rows(drawn)] }]
        };
        let group = Disclosure::new(label, fold, "settledbody").drawn("", flip, body);
        view! { Div "settledtoday" [group] }
    })
}

/// What a person did to a todo on this page, which the page shows before the box answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Tap {
    pub(crate) acting: Acting,
    pub(crate) goes: Goes,
    pub(crate) title: String,
    pub(crate) at: i64,
    /// How many links the todo's stream held when the tap was made.
    links: usize,
    /// The refusals of this todo that stood when the tap was made, each by object and writing:
    /// only a later one is the tap's.
    refused: BTreeSet<(String, u32)>,
}

impl Tap {
    /// The box's refusal of an act made after this tap was, if any: an older one is of another act.
    fn fresh_refusal<'u>(&self, unsent: &'u Unsents, todo: &'u str) -> Option<&'u Refused> {
        refusals(unsent, todo).find(|r| !self.refused.contains(&r.writing()))
    }

    /// Whether the row shows the act: a tending closes nothing and adds a link.
    fn shown(&self, e: &Entry) -> bool {
        match self.acting {
            Acting::Verb(Verb::Tend) => e.stream.len() > self.links,
            Acting::Verb(Verb::Done | Verb::Cancel | Verb::Moot | Verb::Reopen | Verb::Confirm)
            | Acting::Undo(_)
            | Acting::UndoLast
            | Acting::Redo => !is_open(e),
        }
    }

    /// Whether a reading's row ends the tap. A tending changes no state, so its tap stays.
    fn landed(&self, e: &Entry) -> bool {
        match self.goes {
            Goes::Pile { .. } => !is_open(e),
            Goes::List => is_open(e),
            Goes::Stays => true,
        }
    }
}

/// The taps of one page: each todo's last, until a reading holds its effect or the box refuses it.
#[derive(Debug, Clone, Default)]
pub(crate) struct Taps(BTreeMap<String, Tap>);

impl Taps {
    pub(crate) fn take(
        &mut self,
        todo: &str,
        acting: Acting,
        title: &str,
        at: i64,
        links: usize,
        unsent: &Unsents,
    ) {
        match acting.goes() {
            Goes::Stays => {}
            goes => {
                self.0.insert(
                    todo.to_owned(),
                    Tap {
                        acting,
                        goes,
                        title: title.to_owned(),
                        at,
                        links,
                        refused: refusals(unsent, todo).map(Refused::writing).collect(),
                    },
                );
            }
        }
    }

    pub(crate) fn get(&self, todo: &str) -> Option<&Tap> {
        self.0.get(todo)
    }

    /// The act the device keeps of `todo` is dropped, and the todo stands where it was.
    pub(crate) fn dropped(&mut self, todo: &str) {
        self.0.remove(todo);
    }

    /// An act the device did not keep moved nothing; an Undo the notice offered moves its todo back.
    pub(crate) fn heard(&mut self, asked: &Asked, answer: &Answer, at: i64, unsent: &Unsents) {
        match asked {
            Asked::Act { todo, .. } if answered::<Kept>(answer.clone()).is_err() => {
                self.0.remove(todo);
            }
            Asked::Undo { todo, of, title } if pressed(answer) => match of {
                // An undo never goes into the pile, where alone the links are read.
                Undone::By(verb) => self.take(todo, Acting::Undo(*verb), title, at, 0, unsent),
                Undone::LetGo { .. } => self.dropped(todo),
            },
            Asked::Act { .. } | Asked::Undo { .. } | Asked::LetGo => {}
        }
    }

    /// A reading holds the taps whose effect its rows show, and the box's refusals end theirs.
    pub(crate) fn read(&mut self, fold: Option<&Folded>, unsent: &Unsents) {
        self.0.retain(|todo, tap| {
            fold.and_then(|f| f.entry(todo))
                .is_none_or(|e| !tap.landed(e))
                && tap.fresh_refusal(unsent, todo).is_none()
        });
    }

    pub(crate) fn piled(&self, todo: &str) -> Option<&Tap> {
        self.get(todo)
            .filter(|t| matches!(t.goes, Goes::Pile { .. }))
    }
}

fn refusals<'u>(unsent: &'u Unsents, todo: &'u str) -> impl Iterator<Item = &'u Refused> {
    unsent.refused.iter().filter(move |r| r.todo == todo)
}

/// What the readings say of a todo: an act the device keeps first, then the tap, then the unsent act, the refusal, the row.
/// A tapped act is taken only where a row shows it and the list does not name it. A closed row is a later act the box took, so a
/// refusal of an earlier one does not stand on it.
pub(crate) fn stands(
    taps: &Taps,
    unsent: &Unsents,
    e: &Entry,
    closed_today: Option<i64>,
) -> Option<Stands> {
    if let Some(held) = unsent.held.get(&e.todo) {
        return Some(Stands::Held { at: held.until });
    }
    let tap = taps.get(&e.todo);
    let piled = match tap {
        Some(t) => matches!(t.goes, Goes::Pile { .. }),
        None => closed_today.is_some(),
    };
    if !piled {
        return refusals(unsent, &e.todo)
            .next()
            .filter(|_| is_open(e) && tap.is_none())
            .map(|r| Stands::Unsettled(Standing::Refused { why: r.why.clone() }));
    }
    let fresh = tap.and_then(|t| t.fresh_refusal(unsent, &e.todo));
    let at = tap.map(|t| t.at).or(closed_today).unwrap_or_default();
    Some(match (unsent.todos.get(&e.todo), fresh) {
        (Some(Unsent::Sending), _) => Stands::Unsettled(Standing::Sending),
        (Some(Unsent::AwaitingTrust), _) => Stands::Unsettled(Standing::AwaitingTrust),
        (None, Some(r)) => Stands::Unsettled(Standing::Refused { why: r.why.clone() }),
        (None, None) if tap.is_none_or(|t| t.shown(e)) => Stands::Taken { at },
        (None, None) => Stands::Unsettled(Standing::Kept {}),
    })
}
