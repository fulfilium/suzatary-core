//! What a device does with a decision it keeps before any store is read: where the decision
//! stands, and what the next settling of its store does with it.
//!
//! A decision's meaning on the device is the objects that spell its events, one an event. The
//! journal row holds the decision, the name of each of those objects, and whether a try to spell it
//! failed; where an object stands is read off the replica by its name ([`Seen`]), so no state is kept
//! twice. A name is written on the row before its object is appended, so a crash between the two
//! leaves a name no object has, which reads as [`Seen::Nowhere`] and is spelled again.
//!
//! One settling of a store runs at a time on a device. A second leaves the rows as they are and
//! tries again later.
//!
//! THE LAWS (the tests below, over any order of keeps, settlings, crashes, resets, receipts and
//! landings):
//! 1. A keep reads no store, so it answers whatever a store's reading does.
//! 2. At most one object that spells an event of a decision stands, in the replica and in the box.
//! 3. A decision is never lost: the box holds it whole, or the box refused it, or the person let it
//!    go, or the journal still holds it.
//! 4. A reset costs nothing: what it drops is spelled again over the new heads.
//! 5. A refused row keeps the box's words while the card it answers asks for an answer, and goes
//!    when the card stops asking (or the store has no card): an ended row is never spelled again,
//!    whatever a reset does to the refused object.
//! 6. A held row is never spelled before its instant, and a row the person undid inside the hold
//!    is never spelled.
//! 7. Two decisions about one subject are first spelled in the order they were kept: one that
//!    could not be spelled holds back the later ones of its subject, and no other.

use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::replica::writes::Standing as Writing;

/// Whether a try to spell a decision failed, and how often. `why` is the caller's own sum, which
/// the journal never reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Tried<W> {
    Untried,
    /// `since` is the first failure since the last success, in milliseconds on the device's clock.
    Failed {
        why: W,
        since: i64,
        tries: u32,
    },
}

/// Whether the device holds a decision back, so the person can let it go before anything is spelled.
/// `at` is milliseconds on the device's clock. A page that is hidden ends the hold early; the
/// caller then sets the row's hold to `Free`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Hold {
    Free,
    Until { at: i64 },
}

/// What a store says of an object that spells an event of a decision, asked by its name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(tag = "type")]
pub enum Seen {
    /// The replica holds no such object, or let go of it.
    Nowhere,
    /// This replica wrote it, and the box has not taken it or has refused it.
    Unsent { standing: Writing },
    /// The box took the object this replica wrote, and its copy has not landed here yet.
    Taken,
    /// The box's copy has landed, or its later word on the object, or the box already holds what the
    /// decision says.
    Landed,
}

impl Seen {
    /// How far the object has come. A refusal comes before every place a write passes through, since
    /// a decision with one refused object has not been taken.
    fn progress(&self) -> u8 {
        match self {
            Seen::Nowhere => 0,
            Seen::Unsent {
                standing: Writing::Refused { .. },
            } => 1,
            Seen::Unsent {
                standing: Writing::AwaitingTrust,
            } => 2,
            Seen::Unsent {
                standing: Writing::Sending,
            } => 3,
            Seen::Taken => 4,
            Seen::Landed => 5,
        }
    }
}

/// Where a decision stands: what the card, the mark and the report read. The first two are the
/// journal's alone, the next three are the replica's own standing of a write, and the last is the
/// box's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Standing<W> {
    /// The journal holds it until `until`, so Undo can still drop it. Nothing is spelled.
    Held {
        until: i64,
    },
    /// The journal holds it, no object spells it, and no try has failed.
    Kept,
    /// The journal holds it, and the last try to spell it failed.
    Unmade {
        why: W,
        since: i64,
        tries: u32,
    },
    Sending,
    AwaitingTrust,
    Refused {
        why: String,
    },
    Taken,
}

/// What the next settling of a store does with a decision.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Settling {
    /// Spell each of its events that no object stands for.
    Spell,
    /// Leave it: its objects stand and the box has not taken them all, or the box refused it and
    /// the row keeps its words until the person answers again.
    Wait,
    /// Let the row go: the box took it, or refused it and nothing asks for its words any more.
    Drop,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reading<W> {
    pub standing: Standing<W>,
    pub settling: Settling,
}

/// Both readings of a decision from its row and what its store says of each name on the row. A
/// decision stands where the least advanced of its objects does, and one with no name yet stands
/// nowhere. Total.
#[must_use]
pub fn reading<W: Clone>(tried: &Tried<W>, seen: &[Seen], hold: Hold, now: i64) -> Reading<W> {
    let least = seen
        .iter()
        .min_by_key(|s| s.progress())
        .unwrap_or(&Seen::Nowhere);
    let (standing, settling) = match least {
        Seen::Nowhere => match hold {
            Hold::Until { at } if now < at => (Standing::Held { until: at }, Settling::Wait),
            Hold::Until { .. } | Hold::Free => (
                match tried {
                    Tried::Untried => Standing::Kept,
                    Tried::Failed { why, since, tries } => Standing::Unmade {
                        why: why.clone(),
                        since: *since,
                        tries: *tries,
                    },
                },
                Settling::Spell,
            ),
        },
        Seen::Unsent { standing } => match standing {
            Writing::Sending => (Standing::Sending, Settling::Wait),
            Writing::AwaitingTrust => (Standing::AwaitingTrust, Settling::Wait),
            Writing::Refused { why } => (Standing::Refused { why: why.clone() }, Settling::Wait),
        },
        Seen::Taken | Seen::Landed => (Standing::Taken, Settling::Drop),
    };
    Reading { standing, settling }
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use proptest::prelude::*;

    use super::*;

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum State {
        Unsent,
        Taken,
        Refused,
        LetGo,
    }

    /// An event of a decision: the decision's number, and which of its events.
    type Event = (u8, u8);

    /// An object of the replica. `name` tells two spellings of one event apart: a respell rests on
    /// other heads, so it has another name.
    #[derive(Clone, Copy)]
    struct Object {
        event: Event,
        name: u32,
        state: State,
    }

    struct Row {
        /// When it was kept, which orders the rows.
        serial: u32,
        tried: Tried<String>,
        hold: Hold,
        /// The name of the object of each event, once a settling wrote them.
        names: Vec<u32>,
    }

    /// The device and the box, small enough to draw at random.
    #[derive(Default)]
    struct World {
        rows: BTreeMap<u8, Row>,
        now: i64,
        /// Decisions the person undid inside the hold.
        undone: BTreeSet<u8>,
        own: Vec<Object>,
        /// The last name and the last serial given out.
        name: u32,
        serial: u32,
        /// What the settling that holds the device's lock has named and not yet appended.
        writing: Option<Vec<Object>>,
        /// The box's objects this replica holds since its last pull.
        landed: BTreeSet<(Event, u32)>,
        boxed: BTreeSet<(Event, u32)>,
        refused: BTreeSet<u8>,
        let_go: BTreeSet<u8>,
        /// Decisions whose cards no longer ask for an answer.
        closed: BTreeSet<u8>,
        kept: BTreeSet<u8>,
        /// The store's reading throws, so nothing is spelled.
        unreadable: bool,
        /// Decisions the store cannot plan now, though it reads.
        stuck: BTreeSet<u8>,
        /// A pull ended whole since the last reset.
        pulled: bool,
    }

    #[derive(Debug, Clone)]
    enum Act {
        Keep(u8),
        /// A keep that holds for this many milliseconds.
        KeepHeld(u8, i64),
        Tick(i64),
        /// The page is hidden, so every hold ends.
        Hide,
        /// The person presses Undo.
        Undo(u8),
        Settle,
        /// A tab takes the lock and writes the names; it is slow, or frozen, before the append.
        Names,
        /// That tab goes on and appends.
        Appends,
        /// That tab is closed, which frees the lock; its names stay on the rows.
        Dies,
        Reset,
        /// The box takes the post; this replica may or may not hear the receipt.
        Posted(usize),
        Receipt(usize),
        Refusal(usize),
        /// An object the box can never take is let go: it rests on one the box dropped.
        Strand(usize),
        Landing,
        Break,
        Mend,
        Stick(u8),
        Unstick(u8),
        LetGo(u8),
        /// The card of a decision stops asking for an answer.
        Closes(u8),
    }

    fn act() -> impl Strategy<Value = Act> {
        let n = 0..4u8;
        let i = 0..8usize;
        prop_oneof![
            4 => n.clone().prop_map(Act::Keep),
            3 => (n.clone(), 1..40i64).prop_map(|(n, ms)| Act::KeepHeld(n, ms)),
            3 => (1..30i64).prop_map(Act::Tick),
            1 => Just(Act::Hide),
            2 => n.clone().prop_map(Act::Undo),
            4 => Just(Act::Settle),
            2 => Just(Act::Names),
            2 => Just(Act::Appends),
            1 => Just(Act::Dies),
            2 => Just(Act::Reset),
            4 => i.clone().prop_map(Act::Posted),
            3 => i.clone().prop_map(Act::Receipt),
            1 => i.clone().prop_map(Act::Refusal),
            1 => i.prop_map(Act::Strand),
            3 => Just(Act::Landing),
            1 => Just(Act::Break),
            1 => Just(Act::Mend),
            1 => n.clone().prop_map(Act::Stick),
            1 => n.clone().prop_map(Act::Unstick),
            1 => n.clone().prop_map(Act::LetGo),
            1 => n.prop_map(Act::Closes),
        ]
    }

    /// The events a decision makes: one for an even number, two for an odd one.
    fn events(n: u8) -> impl Iterator<Item = Event> {
        (0..=n % 2).map(move |piece| (n, piece))
    }

    /// What a decision is about: 0 and 1 are about one thing, 2 and 3 about another.
    fn subject(n: u8) -> u8 {
        n / 2
    }

    impl World {
        fn seen_by_name(&self, name: u32) -> Seen {
            if self.landed.iter().any(|(_, m)| *m == name) {
                return Seen::Landed;
            }
            match self.own.iter().find(|o| o.name == name).map(|o| o.state) {
                None | Some(State::LetGo) => Seen::Nowhere,
                Some(State::Unsent) => Seen::Unsent {
                    standing: Writing::Sending,
                },
                Some(State::Taken) => Seen::Taken,
                Some(State::Refused) => Seen::Unsent {
                    standing: Writing::Refused {
                        why: "no".to_owned(),
                    },
                },
            }
        }

        fn read(&self, row: &Row) -> Reading<String> {
            let seen: Vec<Seen> = row.names.iter().map(|n| self.seen_by_name(*n)).collect();
            reading(&row.tried, &seen, row.hold, self.now)
        }

        /// A settling up to its append: every row read in the order it was kept, and the names of what
        /// is spelled written on the rows.
        fn names(&mut self) {
            // The page waits for a pull that ended whole before it reads the store again.
            if !self.pulled || self.writing.is_some() {
                return;
            }
            let mut order: Vec<(u32, u8)> = self.rows.iter().map(|(n, r)| (r.serial, *n)).collect();
            order.sort_unstable();
            let mut writing = Vec::new();
            let mut behind = BTreeSet::new();
            for (_, n) in order {
                let Some(row) = self.rows.get(&n) else {
                    continue;
                };
                let read = self.read(row);
                // A refused row ends with its card.
                let ended =
                    matches!(read.standing, Standing::Refused { .. }) && self.closed.contains(&n);
                match read.settling {
                    Settling::Wait if ended => {
                        self.rows.remove(&n);
                    }
                    Settling::Drop => {
                        self.rows.remove(&n);
                    }
                    Settling::Wait => {}
                    Settling::Spell if behind.contains(&subject(n)) => {}
                    Settling::Spell if self.unreadable || self.stuck.contains(&n) => {
                        behind.insert(subject(n));
                        self.fail(n);
                    }
                    Settling::Spell => writing.extend(self.name_missing(n)),
                }
            }
            self.writing = Some(writing);
        }

        fn fail(&mut self, n: u8) {
            if let Some(row) = self.rows.get_mut(&n) {
                let failures = match row.tried {
                    Tried::Untried => 0,
                    Tried::Failed { tries, .. } => tries,
                };
                row.tried = Tried::Failed {
                    why: "unreadable".to_owned(),
                    since: 0,
                    tries: failures + 1,
                };
            }
        }

        fn name_missing(&mut self, n: u8) -> Vec<Object> {
            let Some(mut row) = self.rows.remove(&n) else {
                return Vec::new();
            };
            assert!(
                match row.hold {
                    Hold::Free => true,
                    Hold::Until { at } => at <= self.now,
                },
                "decision {n} spelled inside its hold"
            );
            let mut made = Vec::new();
            let before = row.names.clone();
            row.names = events(n)
                .enumerate()
                .map(|(i, event)| match before.get(i) {
                    Some(name) if self.seen_by_name(*name) != Seen::Nowhere => *name,
                    Some(_) | None => {
                        self.name += 1;
                        made.push(Object {
                            event,
                            name: self.name,
                            state: State::Unsent,
                        });
                        self.name
                    }
                })
                .collect();
            if before.is_empty() {
                self.first_spelled_in_order(n, row.serial);
            }
            self.rows.insert(n, row);
            made
        }

        fn first_spelled_in_order(&self, n: u8, serial: u32) {
            for (m, other) in &self.rows {
                assert!(
                    subject(*m) != subject(n)
                        || other.serial > serial
                        || !other.names.is_empty()
                        || matches!(self.read(other).standing, Standing::Held { .. }),
                    "decision {n} was spelled before {m}, kept earlier about the same thing"
                );
            }
        }

        fn append(&mut self) {
            self.own.extend(self.writing.take().into_iter().flatten());
        }

        fn keep(&mut self, n: u8, hold: Hold) {
            // Kept again while its row stands, it is the same row; after that it is another decision.
            if !self.kept.insert(n) {
                return;
            }
            self.serial += 1;
            let row = Row {
                serial: self.serial,
                tried: Tried::Untried,
                hold,
                names: Vec::new(),
            };
            // Law 1: the decision stands `Kept` or `Held` whatever the store does.
            let want = match hold {
                Hold::Until { at } if self.now < at => Standing::Held { until: at },
                Hold::Until { .. } | Hold::Free => Standing::Kept,
            };
            assert_eq!(self.read(&row).standing, want);
            self.rows.insert(n, row);
        }

        fn at(&mut self, i: usize) -> Option<&mut Object> {
            let len = self.own.len();
            (len > 0).then(|| &mut self.own[i % len])
        }

        fn is_boxed(&self, o: Object) -> bool {
            self.boxed.contains(&(o.event, o.name))
        }

        fn apply(&mut self, a: &Act) {
            match *a {
                Act::Keep(n) => self.keep(n, Hold::Free),
                Act::KeepHeld(n, ms) => {
                    let at = self.now + ms;
                    self.keep(n, Hold::Until { at });
                }
                Act::Tick(ms) => self.now += ms,
                Act::Hide => {
                    for row in self.rows.values_mut() {
                        row.hold = Hold::Free;
                    }
                }
                Act::Undo(n) => {
                    let held = self
                        .rows
                        .get(&n)
                        .is_some_and(|r| matches!(self.read(r).standing, Standing::Held { .. }));
                    if held {
                        self.rows.remove(&n);
                        self.undone.insert(n);
                        self.let_go.insert(n);
                    }
                }
                Act::Settle => {
                    if self.writing.is_none() {
                        self.names();
                        self.append();
                    }
                }
                Act::Names => self.names(),
                Act::Appends => self.append(),
                Act::Dies => self.writing = None,
                // What a reset drops is what the box has not taken as far as this replica knows.
                Act::Reset => {
                    self.own
                        .retain(|o| !matches!(o.state, State::Unsent | State::LetGo));
                    self.landed.clear();
                    self.pulled = false;
                }
                Act::Posted(i) => {
                    if let Some(o) = self.at(i).copied().filter(|o| o.state == State::Unsent) {
                        self.boxed.insert((o.event, o.name));
                    }
                }
                Act::Receipt(i) => self.answer(i, true, State::Taken),
                Act::Refusal(i) => self.answer(i, false, State::Refused),
                Act::Strand(i) => self.answer(i, false, State::LetGo),
                Act::Landing => {
                    self.landed.clone_from(&self.boxed);
                    self.pulled = true;
                }
                Act::Break => self.unreadable = true,
                Act::Mend => self.unreadable = false,
                Act::Stick(n) => {
                    self.stuck.insert(n);
                }
                Act::Unstick(n) => {
                    self.stuck.remove(&n);
                }
                Act::Closes(n) => {
                    self.closed.insert(n);
                }
                // A named row is let go under the lock alone: its object may be about to be appended.
                Act::LetGo(n) => {
                    let unmade = self.rows.get(&n).is_some_and(|r| {
                        (r.names.is_empty() || self.writing.is_none())
                            && matches!(self.read(r).standing, Standing::Unmade { .. })
                    });
                    if unmade {
                        self.rows.remove(&n);
                        self.let_go.insert(n);
                    }
                }
            }
        }

        /// The box's word on an object it holds (`boxed`) or does not, heard by the replica.
        fn answer(&mut self, i: usize, boxed: bool, state: State) {
            let Some(o) = self.at(i).copied() else {
                return;
            };
            if o.state == State::Unsent && self.is_boxed(o) == boxed {
                if state == State::Refused {
                    self.refused.insert(o.event.0);
                }
                if let Some(o) = self.at(i) {
                    o.state = state;
                }
            }
        }

        fn one_object_an_event_stands(&self) {
            let standing: Vec<Event> = self
                .own
                .iter()
                .filter(|o| o.state != State::LetGo)
                .map(|o| o.event)
                .collect();
            let boxed: Vec<Event> = self.boxed.iter().map(|(e, _)| *e).collect();
            for (place, events) in [("the replica", standing), ("the box", boxed)] {
                let once: BTreeSet<&Event> = events.iter().collect();
                assert_eq!(
                    once.len(),
                    events.len(),
                    "{place} holds an event twice: {events:?}"
                );
            }
        }
    }

    /// Everything that can happen once the reading is mended, every tab goes on and the box answers.
    fn drain(w: &mut World) {
        w.apply(&Act::Appends);
        w.unreadable = false;
        w.stuck.clear();
        w.apply(&Act::Tick(1000));
        for _ in 0..3 {
            w.apply(&Act::Landing);
            w.apply(&Act::Settle);
            for i in 0..w.own.len() {
                w.apply(&Act::Posted(i));
                w.apply(&Act::Receipt(i));
            }
        }
        w.apply(&Act::Landing);
        w.apply(&Act::Settle);
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(2000))]
        #[test]
        fn a_decision_is_spelled_once_and_never_lost(acts in prop::collection::vec(act(), 0..64)) {
            let mut w = World::default();
            for a in &acts {
                w.apply(a);
                w.one_object_an_event_stands();
            }
            drain(&mut w);
            w.one_object_an_event_stands();
            for n in &w.undone {
                prop_assert!(!w.own.iter().any(|o| o.event.0 == *n), "undone decision {n} was spelled");
            }
            for n in &w.kept {
                let box_has = events(*n).all(|e| w.boxed.iter().any(|(b, _)| *b == e));
                prop_assert!(
                    box_has || w.refused.contains(n) || w.let_go.contains(n),
                    "decision {n} was lost"
                );
            }
        }
    }
}
