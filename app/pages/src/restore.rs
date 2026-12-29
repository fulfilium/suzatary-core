//! A page opens where the owner left it: the offset of its box and the folds open in it, kept for
//! the route on this device.
//!
//! The device keeps one shelf, the places of the last `KEPT` routes, oldest first. A page holds a
//! `Restore` for its route and tells it what the shelf says (`shelf`), where the box last rested
//! (`rested`), which folds are open (`opened`) and that its content is drawn (`drawn`). The restore moves the box
//! once, at the first draw that has the content, and records places from then on, never before: a
//! box still at the top would write over what the shelf holds.

use prodrome_json::FromJson;
use serde::Serialize;
use suzatary_base::opaque::{self, Opaque};
use ts_rs::TS;
use viewtree::Answer;
use viewtree::kit::Reading;

use crate::runtime::{AppEffect, Effect, Local, Place, Register};
use prosopon::read;

/// The register of this device that holds the shelf.
const SHELF: &str = "places";

/// How many routes the shelf holds; a new one drops the oldest.
const KEPT: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson, TS)]
pub(crate) struct Resting {
    /// Pixels from the top of the box.
    pub(crate) y: u32,
    pub(crate) at: Place,
}

/// What the device keeps for a route: where the box rested, and the page's open folds, each as the
/// page prints its key.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson)]
pub(crate) struct Rested {
    pub(crate) y: u32,
    pub(crate) at: Place,
    pub(crate) open: Vec<String>,
}

/// Where the box goes on the page's first draw with content.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
pub(crate) enum Lands {
    At {
        y: u32,
    },
    /// The page places the box itself.
    Own,
}

/// Whether the reader's place at the end of the page is a place to restore.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ends {
    /// The page opens at its top, so a place at the end is an offset like another.
    Top,
    /// The page opens at its newest turn, so a place at the end is the page's own rule.
    Newest,
}

/// What the box is told once its page is placed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Restoring {
    lands: Lands,
    open: Vec<String>,
}

impl Restoring {
    /// Whether the box is moved here, so the page must not place it too.
    pub(crate) fn moves(&self) -> bool {
        matches!(self.lands, Lands::At { .. })
    }

    /// The folds the page opens again.
    pub(crate) fn open(&self) -> &[String] {
        &self.open
    }

    fn effect<A>(self) -> Effect<A> {
        Effect::Other(AppEffect::Restore { lands: self.lands })
    }
}

/// What the box is told, where the restore placed it.
pub(crate) fn effects<A>(restoring: Option<Restoring>) -> Vec<Effect<A>> {
    restoring.map(Restoring::effect).into_iter().collect()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, FromJson)]
struct Entry {
    route: String,
    rested: Rested,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Shelf(Vec<Entry>);

impl Shelf {
    fn of(reading: Reading<Answer>) -> Option<Shelf> {
        match read::<Opaque>(reading) {
            Reading::Val { v } => Some(Shelf(opaque::typed(&v.0).unwrap_or_default())),
            Reading::Error { .. } => Some(Shelf::default()),
            Reading::Loading => None,
        }
    }

    fn at(&self, route: &str) -> Option<&Rested> {
        self.0.iter().find(|e| e.route == route).map(|e| &e.rested)
    }

    /// `rested` as the newest entry, the oldest dropped past `KEPT`.
    fn with(&self, route: &str, rested: Rested) -> Shelf {
        let mut entries: Vec<Entry> = self
            .0
            .iter()
            .filter(|e| e.route != route)
            .cloned()
            .collect();
        entries.push(Entry {
            route: route.to_owned(),
            rested,
        });
        let over = entries.len().saturating_sub(KEPT);
        entries.drain(..over);
        Shelf(entries)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Stage {
    /// The shelf is not read, and the content is not drawn.
    Reading,
    /// The content is drawn before the shelf is read.
    Drawn,
    /// The shelf holds a place for the route, and the content is not drawn.
    Waiting(Rested),
    /// The owner changed a fold before the shelf was read, so the shelf is read for the others' places and restores nothing.
    Acted,
    /// Nothing is left to place; places are recorded.
    Watching,
}

#[derive(Debug, Clone)]
pub(crate) struct Restore {
    route: String,
    ends: Ends,
    stage: Stage,
    shelf: Shelf,
    /// The folds the page says are open now.
    open: Vec<String>,
}

impl Restore {
    /// `open` is the folds the page opens with, which no one has set.
    pub(crate) fn new(route: String, ends: Ends, open: Vec<String>) -> Restore {
        Restore {
            route,
            ends,
            stage: Stage::Reading,
            shelf: Shelf::default(),
            open,
        }
    }

    /// The readings the page listens to: the shelf, then the box.
    pub(crate) fn watching() -> [Local; 2] {
        [
            Local::Kept {
                key: SHELF.to_owned(),
            },
            Local::Rested,
        ]
    }

    fn placed(&self, rested: &Rested) -> Restoring {
        let lands = match (self.ends, rested.at) {
            (Ends::Newest, Place::Bottom) => Lands::Own,
            (Ends::Newest | Ends::Top, Place::Bottom | Place::Above) => Lands::At { y: rested.y },
        };
        Restoring {
            lands,
            open: rested.open.clone(),
        }
    }

    /// The shelf as the device holds it.
    pub(crate) fn shelf(&mut self, reading: Reading<Answer>) -> Option<Restoring> {
        let read = Shelf::of(reading)?;
        let kept = read.at(&self.route).cloned();
        self.shelf = read;
        match (std::mem::replace(&mut self.stage, Stage::Watching), kept) {
            (Stage::Reading, Some(rested)) => {
                self.stage = Stage::Waiting(rested);
                None
            }
            (Stage::Drawn, Some(rested)) => Some(self.placed(&rested)),
            (Stage::Waiting(was), _) => {
                self.stage = Stage::Waiting(was);
                None
            }
            (Stage::Reading | Stage::Drawn, None) | (Stage::Acted | Stage::Watching, _) => None,
        }
    }

    /// The first draw that has the content.
    pub(crate) fn drawn(&mut self) -> Option<Restoring> {
        match std::mem::replace(&mut self.stage, Stage::Watching) {
            Stage::Reading | Stage::Drawn => {
                self.stage = Stage::Drawn;
                None
            }
            Stage::Waiting(rested) => Some(self.placed(&rested)),
            Stage::Acted => {
                self.stage = Stage::Acted;
                None
            }
            Stage::Watching => None,
        }
    }

    /// The page placed the box for a reason of its own, so nothing is restored.
    pub(crate) fn abandon(&mut self) {
        self.stage = Stage::Watching;
    }

    /// Where the box rested: kept for the route once the page is placed.
    pub(crate) fn rested<A>(&mut self, reading: Reading<Answer>) -> Vec<Effect<A>> {
        let Reading::Val { v } = read::<Resting>(reading) else {
            return Vec::new();
        };
        self.keep(Rested {
            y: v.y,
            at: v.at,
            open: self.open.clone(),
        })
    }

    /// The folds the page has open, kept with the place the box last rested at.
    pub(crate) fn opened<A>(&mut self, open: Vec<String>) -> Vec<Effect<A>> {
        if self.stage == Stage::Drawn && open != self.open {
            self.stage = Stage::Acted;
        }
        self.open = open;
        let (y, at) = self
            .shelf
            .at(&self.route)
            .map_or((0, Place::Above), |r| (r.y, r.at));
        self.keep(Rested {
            y,
            at,
            open: self.open.clone(),
        })
    }

    fn keep<A>(&mut self, rested: Rested) -> Vec<Effect<A>> {
        match self.stage {
            Stage::Watching if self.shelf.at(&self.route) != Some(&rested) => {
                self.shelf = self.shelf.with(&self.route, rested);
                vec![Effect::Other(AppEffect::SetRegister {
                    register: Register::Kept {
                        key: SHELF.to_owned(),
                    },
                    value: serde_json::to_value(&self.shelf.0).unwrap_or(serde_json::Value::Null),
                })]
            }
            Stage::Watching | Stage::Reading | Stage::Drawn | Stage::Acted | Stage::Waiting(_) => {
                Vec::new()
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use viewtree::Text;

    fn shelf_of(route: &str, open: &[&str]) -> Reading<Answer> {
        let entries = serde_json::json!([{
            "route": route,
            "rested": { "y": 0, "at": "above", "open": open },
        }]);
        Reading::Val {
            v: Answer::Done {
                body: Text::printed(&entries),
            },
        }
    }

    /// The shelf is read from the device and can answer after the page is drawn, and the owner may
    /// have changed a fold by then, so what the shelf says about the folds never overrides it.
    #[test]
    fn a_late_shelf_never_undoes_what_the_owner_did_first() {
        let shelf = || shelf_of("inbox", &["card"]);
        let owner_acts: [&[Vec<String>]; 3] = [
            &[vec!["card".into()], vec![]],
            &[vec!["card".into()]],
            &[vec!["other".into()]],
        ];
        for acts in owner_acts {
            let mut r = Restore::new("inbox".into(), Ends::Top, vec!["detail".into()]);
            assert!(r.drawn().is_none());
            for open in acts {
                r.opened::<()>(open.clone());
            }
            assert!(r.shelf(shelf()).is_none(), "{acts:?}");
        }
        let mut r = Restore::new("inbox".into(), Ends::Top, vec!["detail".into()]);
        assert!(r.drawn().is_none());
        r.opened::<()>(vec!["detail".into()]);
        let restoring = r
            .shelf(shelf())
            .expect("an owner who did nothing is restored");
        assert_eq!(restoring.open(), ["card".to_owned()]);
    }
}
