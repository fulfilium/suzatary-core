//! What a control draws of an ask of the box whose result the history does not show yet, read
//! from the asks store. A card's answer is drawn from the Inbox's own part (`shared::Stance`).
//! A write a page has sent and the tab has not yet kept is the page's own effect in flight,
//! which no replica holds.

use prodrome_json::FromJson;
use ts_rs::TS;
use viewtree::Attr::Class;
use viewtree::{Node, view};

use crate::chrome::{inline_wait, para};
use crate::runtime::Act;

/// The latest asking of each ask a page draws, as the tab's asks store holds them.
#[derive(Debug, Clone, Default, PartialEq, Eq, FromJson, TS)]
pub(crate) struct Asks {
    pub(crate) asked: Vec<AskRow>,
}

#[derive(Debug, Clone, PartialEq, Eq, FromJson, TS)]
pub(crate) struct AskRow {
    pub(crate) act: Act,
    /// The asking's name: asking again is another.
    pub(crate) asking: String,
    pub(crate) standing: Standing,
}

/// Where an asking stands: no answer rests on it, or the box's.
#[derive(Debug, Clone, PartialEq, Eq, FromJson, TS)]
#[serde(tag = "type")]
pub(crate) enum Standing {
    Waiting,
    Done,
    /// The effect stood already when the box looked.
    Found,
    Declined {
        reason: String,
    },
    /// Two different answers stand beside each other.
    Conflict,
}

impl Standing {
    const fn did(&self) -> bool {
        matches!(self, Standing::Done | Standing::Found)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Pending {
    /// Nothing waits and nothing was refused: the control is drawn from the history alone. `Heard::control`
    /// hides a control whose ask the box has done.
    Quiet,
    Waiting,
    /// Nothing was done; shown until the person asks again.
    Refused {
        e: String,
    },
}

/// What a page last read of the asks, nothing until its first reading.
#[derive(Debug, Clone, Default)]
pub(crate) struct Heard(Option<Asks>);

impl Heard {
    /// Takes the reading `now`, and says which asks the box has done since the last one, so a
    /// page that drew what the box holds reads it again. A reading that skipped the waiting
    /// state still says it: it names the asking, not only where it stands. The first reading
    /// says none, since the page reads the box itself as it opens.
    pub(crate) fn hear(&mut self, now: Asks) -> Vec<Act> {
        let was = self.0.replace(now);
        let (Some(was), Some(now)) = (was, self.0.as_ref()) else {
            return Vec::new();
        };
        now.asked
            .iter()
            .filter(|n| n.standing.did())
            .filter(|n| {
                !was.asked
                    .iter()
                    .any(|w| w.asking == n.asking && w.standing.did())
            })
            .map(|n| n.act.clone())
            .collect()
    }

    fn latest(&self, act: &Act) -> Option<&Standing> {
        self.0
            .iter()
            .flat_map(|asks| &asks.asked)
            .find(|asking| asking.act == *act)
            .map(|asking| &asking.standing)
    }

    /// Where the latest asking of `act` stands, as `Quiet` where there is none.
    #[must_use]
    pub(crate) fn about(&self, act: &Act) -> Pending {
        self.latest(act)
            .map_or(Pending::Quiet, |standing| match standing {
                Standing::Waiting => Pending::Waiting,
                Standing::Done | Standing::Found => Pending::Quiet,
                Standing::Declined { reason } => Pending::Refused { e: reason.clone() },
                Standing::Conflict => Pending::Refused {
                    e: "The box answered this two ways; the owner reads both.".to_owned(),
                },
            })
    }

    /// Where the control that asks `act` stands; none once the box has done it, whether or not the
    /// history has been read again.
    #[must_use]
    pub(crate) fn standing(&self, act: &Act) -> Option<Pending> {
        (!self.latest(act).is_some_and(Standing::did)).then(|| self.about(act))
    }

    /// The control that asks `act`: `idle` at rest, `doing` in a span of `class` while the box has
    /// not answered, the box's refusal beside `idle` until the person asks again, and nothing once
    /// the box has done it.
    pub(crate) fn control<M>(
        &self,
        act: &Act,
        class: &'static str,
        doing: &str,
        idle: impl FnOnce() -> Node<M>,
    ) -> Option<Node<M>> {
        self.standing(act).map(|standing| match standing {
            Pending::Quiet => idle(),
            Pending::Waiting => view! { Span {Class => class} [inline_wait(), doing] },
            Pending::Refused { e } => view! { Span {Class => class} [para("problem", e), idle()] },
        })
    }
}

impl Pending {
    /// Waiting while a write is in flight from this page, else what the replicas say.
    #[must_use]
    pub(crate) fn or(self, sending: bool) -> Pending {
        if sending && self == Pending::Quiet {
            Pending::Waiting
        } else {
            self
        }
    }

    /// Asked and not answered no.
    #[must_use]
    pub(crate) const fn waits(&self) -> bool {
        matches!(self, Pending::Waiting)
    }
}
