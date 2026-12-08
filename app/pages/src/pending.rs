//! What a control draws of a write whose result the history does not show yet, read from the
//! replicas alone: the asks store for an ask of the box, the card's own row for a tap.
//! A write a page has sent and the tab has not yet kept is the page's own effect in flight,
//! which no replica holds.

use prodrome_json::FromJson;
use suzatary_topics::wire::topics::TapDrawn;
use ts_rs::TS;

use crate::runtime::Act;

/// The latest asking of each ask a page draws, as the tab's asks store holds them.
#[derive(Debug, Clone, Default, PartialEq, Eq, FromJson, TS)]
pub struct Asks {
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
    /// Nothing waits and nothing was refused: the control is drawn from the history alone, which
    /// shows an answered ask's effect.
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

    /// Where the latest asking of `act` stands, as `Quiet` where there is none.
    #[must_use]
    pub(crate) fn about(&self, act: &Act) -> Pending {
        self.0
            .iter()
            .flat_map(|asks| &asks.asked)
            .find(|asking| asking.act == *act)
            .map_or(Pending::Quiet, |asking| match &asking.standing {
                Standing::Waiting => Pending::Waiting,
                Standing::Done | Standing::Found => Pending::Quiet,
                Standing::Declined { reason } => Pending::Refused { e: reason.clone() },
                Standing::Conflict => Pending::Refused {
                    e: "The box answered this two ways; the owner reads both.".to_owned(),
                },
            })
    }
}

impl Pending {
    /// The words the box's door gave a refused tap are the card's own; a tap kept or at the box
    /// is drawn as its own line.
    #[must_use]
    pub(crate) fn of_tap(tapped: &TapDrawn) -> Pending {
        match tapped {
            TapDrawn::Refused { why, .. } => Pending::Refused {
                e: format!("Not taken by the box: {why}"),
            },
            TapDrawn::Quiet {} | TapDrawn::Held { .. } | TapDrawn::AtBox { .. } => Pending::Quiet,
        }
    }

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
