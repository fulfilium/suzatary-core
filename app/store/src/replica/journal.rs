//! What a device does with a decision it keeps before any store is read: where the decision
//! stands, and what the next settling of its store does with it.
//!
//! A decision's meaning on the device is the object of a replica that spells its event, and that
//! is zero or one object. The journal row holds only the decision and whether a try to spell it
//! failed; everything else is read off the replica ([`Seen`]), so no state is kept twice.
//!
//! THE LAWS (the tests below, over any order of keeps, settlings, crashes, resets, receipts and
//! landings):
//! 1. A keep reads no store, so it answers whatever a store's reading does.
//! 2. No replica holds two objects that spell one decision's event.
//! 3. A decision is never lost: the box holds it, or the box refused it, or the person let it go,
//!    or the journal still holds it.
//! 4. A reset costs nothing: what it drops is spelled again over the new heads.
//! 5. A refused row keeps the box's words while the card it answers asks for an answer, and goes
//!    when the card stops asking (or the store has no card): an ended row is never spelled again,
//!    whatever a reset does to the refused object.
//! 6. A held row is never spelled before its instant, and a row the person undid inside the hold
//!    is never spelled.

use serde::{Deserialize, Serialize};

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

/// What a store says of the object that spells a decision's event.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum Seen {
    /// No object spells it.
    Nowhere,
    /// An object this replica wrote spells it, and the box has not taken it or has refused it.
    Unsent { standing: Writing },
    /// The box took the object this replica wrote, and its copy has not landed here yet.
    Taken,
    /// The box's copy has landed, or the box already holds what the decision says.
    Landed,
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
    /// Spell it as an object.
    Spell,
    /// Leave it: an object spells it and the box has not landed its copy, or the box refused it and
    /// the row keeps its words until the person answers again.
    Wait,
    /// Let the row go: the box holds it.
    Drop,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reading<W> {
    pub standing: Standing<W>,
    pub settling: Settling,
}

/// Both readings of a decision from its row and what its store says. Total.
#[must_use]
pub fn reading<W: Clone>(tried: &Tried<W>, seen: &Seen, hold: Hold, now: i64) -> Reading<W> {
    let (standing, settling) = match seen {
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
        Seen::Taken => (Standing::Taken, Settling::Wait),
        Seen::Landed => (Standing::Taken, Settling::Drop),
    };
    Reading { standing, settling }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use proptest::prelude::*;

    use super::*;

    #[derive(Clone, Copy, PartialEq, Eq)]
    enum State {
        Unsent,
        Taken,
        Refused,
    }

    /// An object of the replica: the decision it spells, a serial that tells two spellings of
    /// one decision apart (a respell rests on other heads, so it is another name), and its answer.
    #[derive(Clone, Copy)]
    struct Object {
        decision: u8,
        serial: u32,
        state: State,
    }

    /// The device and the box, small enough to draw at random. A decision's event is its number.
    #[derive(Default)]
    struct World {
        rows: std::collections::BTreeMap<u8, Tried<String>>,
        /// The hold of each row that has one, and the device's clock.
        holds: std::collections::BTreeMap<u8, Hold>,
        now: i64,
        /// Decisions the person undid inside the hold, and the ones kept again since.
        undone: BTreeSet<u8>,
        own: Vec<Object>,
        serial: u32,
        /// Landed: the box's objects this replica holds since its last pull.
        landed: BTreeSet<u8>,
        /// The box's objects, by decision and serial.
        boxed: BTreeSet<(u8, u32)>,
        refused: BTreeSet<u8>,
        let_go: BTreeSet<u8>,
        /// Decisions whose cards no longer ask for an answer.
        closed: BTreeSet<u8>,
        kept: BTreeSet<u8>,
        /// The store's reading throws, so nothing is spelled.
        unreadable: bool,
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
        Reset,
        /// The box takes the post; this replica may or may not hear the receipt.
        Posted(usize),
        Receipt(usize),
        Refusal(usize),
        Landing,
        Break,
        Mend,
        LetGo(u8),
        /// The card of a decision stops asking for an answer.
        Closes(u8),
    }

    fn act() -> impl Strategy<Value = Act> {
        let n = 0..4u8;
        let i = 0..4usize;
        prop_oneof![
            4 => n.clone().prop_map(Act::Keep),
            3 => (n.clone(), 1..40i64).prop_map(|(n, ms)| Act::KeepHeld(n, ms)),
            3 => (1..30i64).prop_map(Act::Tick),
            1 => Just(Act::Hide),
            2 => n.clone().prop_map(Act::Undo),
            4 => Just(Act::Settle),
            2 => Just(Act::Reset),
            3 => i.clone().prop_map(Act::Posted),
            2 => i.clone().prop_map(Act::Receipt),
            1 => i.prop_map(Act::Refusal),
            3 => Just(Act::Landing),
            1 => Just(Act::Break),
            1 => Just(Act::Mend),
            1 => n.clone().prop_map(Act::LetGo),
            1 => n.prop_map(Act::Closes),
        ]
    }

    impl World {
        fn seen(&self, n: u8) -> Seen {
            if self.landed.contains(&n) {
                return Seen::Landed;
            }
            match self.own.iter().find(|o| o.decision == n).map(|o| o.state) {
                None => Seen::Nowhere,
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

        fn settle(&mut self) {
            // The page waits for a pull that ended whole before it reads the store again.
            if !self.pulled {
                return;
            }
            for n in self.rows.keys().copied().collect::<Vec<_>>() {
                let tried = self.rows[&n].clone();
                let hold = self.hold(n);
                let read = reading(&tried, &self.seen(n), hold, self.now);
                // A refused row ends with its card.
                let ended =
                    matches!(read.standing, Standing::Refused { .. }) && self.closed.contains(&n);
                match read.settling {
                    Settling::Wait if ended => {
                        self.rows.remove(&n);
                        self.holds.remove(&n);
                    }
                    Settling::Drop => {
                        self.rows.remove(&n);
                        self.holds.remove(&n);
                    }
                    Settling::Wait => {}
                    Settling::Spell if self.unreadable => {
                        let failures = match tried {
                            Tried::Untried => 0,
                            Tried::Failed { tries, .. } => tries,
                        };
                        self.rows.insert(
                            n,
                            Tried::Failed {
                                why: "unreadable".to_owned(),
                                since: 0,
                                tries: failures + 1,
                            },
                        );
                    }
                    Settling::Spell => {
                        assert!(
                            match hold {
                                Hold::Free => true,
                                Hold::Until { at } => at <= self.now,
                            },
                            "decision {n} spelled inside its hold"
                        );
                        self.serial += 1;
                        self.own.push(Object {
                            decision: n,
                            serial: self.serial,
                            state: State::Unsent,
                        });
                    }
                }
            }
        }

        fn keep(&mut self, n: u8, hold: Hold) {
            if self.rows.contains_key(&n) {
                return;
            }
            self.rows.insert(n, Tried::Untried);
            self.holds.insert(n, hold);
            self.kept.insert(n);
            self.undone.remove(&n);
            // Law 1: the keep read no store, and the decision stands `Kept` or `Held` over a store that does not read.
            if self.seen(n) == Seen::Nowhere {
                let want = match hold {
                    Hold::Until { at } if self.now < at => Standing::Held { until: at },
                    Hold::Until { .. } | Hold::Free => Standing::Kept,
                };
                assert_eq!(
                    reading(&Tried::<String>::Untried, &Seen::Nowhere, hold, self.now).standing,
                    want
                );
            }
        }

        fn hold(&self, n: u8) -> Hold {
            self.holds.get(&n).copied().unwrap_or(Hold::Free)
        }

        fn at(&mut self, i: usize) -> Option<&mut Object> {
            let len = self.own.len();
            (len > 0).then(|| &mut self.own[i % len])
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
                    for h in self.holds.values_mut() {
                        *h = Hold::Free;
                    }
                }
                Act::Undo(n) => {
                    let held = self.rows.get(&n).is_some_and(|t| {
                        matches!(
                            reading(t, &self.seen(n), self.hold(n), self.now).standing,
                            Standing::Held { .. }
                        )
                    });
                    if held {
                        self.rows.remove(&n);
                        self.holds.remove(&n);
                        self.undone.insert(n);
                        self.let_go.insert(n);
                    }
                }
                Act::Settle => self.settle(),
                // What a reset drops is what the box has not taken as far as this replica knows.
                Act::Reset => {
                    self.own.retain(|o| o.state != State::Unsent);
                    self.landed.clear();
                    self.pulled = false;
                }
                Act::Posted(i) => {
                    if let Some(o) = self.at(i).copied().filter(|o| o.state == State::Unsent) {
                        self.boxed.insert((o.decision, o.serial));
                    }
                }
                Act::Receipt(i) => {
                    let boxed = self.boxed.clone();
                    if let Some(o) = self
                        .at(i)
                        .filter(|o| boxed.contains(&(o.decision, o.serial)))
                    {
                        o.state = State::Taken;
                    }
                }
                Act::Refusal(i) => {
                    let boxed = self.boxed.clone();
                    let mut refused = None;
                    if let Some(o) = self.at(i).filter(|o| {
                        o.state == State::Unsent && !boxed.contains(&(o.decision, o.serial))
                    }) {
                        o.state = State::Refused;
                        refused = Some(o.decision);
                    }
                    self.refused.extend(refused);
                }
                Act::Landing => {
                    self.landed = self.boxed.iter().map(|(n, _)| *n).collect();
                    self.pulled = true;
                }
                Act::Break => self.unreadable = true,
                Act::Mend => self.unreadable = false,
                Act::Closes(n) => {
                    self.closed.insert(n);
                }
                // The person lets go of a decision the device could not make: the only way a row leaves unspelled.
                Act::LetGo(n) => {
                    if matches!(
                        reading(
                            &self.rows.get(&n).cloned().unwrap_or(Tried::Untried),
                            &self.seen(n),
                            self.hold(n),
                            self.now
                        )
                        .standing,
                        Standing::Unmade { .. }
                    ) && self.rows.remove(&n).is_some()
                    {
                        self.holds.remove(&n);
                        self.let_go.insert(n);
                    }
                }
            }
        }

        fn replica_holds_one_object_a_decision(&self) {
            for o in &self.own {
                assert_eq!(
                    self.own.iter().filter(|p| p.decision == o.decision).count(),
                    1,
                    "the replica spells decision {} twice",
                    o.decision
                );
            }
        }

        fn box_holds_one_object_a_decision(&self) {
            for (n, _) in &self.boxed {
                assert_eq!(
                    self.boxed.iter().filter(|(m, _)| m == n).count(),
                    1,
                    "the box holds decision {n} twice"
                );
            }
        }
    }

    /// Everything that can happen once the reading is mended and the box answers.
    fn drain(w: &mut World) {
        w.unreadable = false;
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
        fn a_decision_is_spelled_once_and_never_lost(acts in prop::collection::vec(act(), 0..48)) {
            let mut w = World::default();
            for a in &acts {
                w.apply(a);
                w.replica_holds_one_object_a_decision();
                w.box_holds_one_object_a_decision();
            }
            drain(&mut w);
            w.replica_holds_one_object_a_decision();
            w.box_holds_one_object_a_decision();
            for n in &w.undone {
                prop_assert!(!w.own.iter().any(|o| o.decision == *n), "undone decision {n} was spelled");
            }
            for n in &w.kept {
                let box_has = w.boxed.iter().any(|(m, _)| m == n);
                prop_assert!(
                    box_has || w.refused.contains(n) || w.let_go.contains(n),
                    "decision {n} was lost"
                );
            }
        }
    }
}
