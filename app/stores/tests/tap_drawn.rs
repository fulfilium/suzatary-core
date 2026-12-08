//! The card's tap line over a replica that grows (docs/LOCALTAPS-PLAN-2026-11-23.md §3, laws 4
//! and 5): what a card says of the owner's tap is read from the taps and outcomes the replica
//! holds, moves only forward as it grows, and reads a refusal until the person taps again.
//!
//! A replica here is the box's objects (its taps and responses, in the order it took them), the
//! taps this device wrote that the box does not hold, and the taps the box refused for good.

use std::collections::BTreeSet;

use prodrome_data::event::{Actor, Hash};
use prodrome_data::literal::Datetime;
use proptest::prelude::*;

use prodrome_data::sign::Signature;
use suzatary_base::capability::Secret;
use suzatary_inbox::secretary::card_key::CardKey;
use suzatary_inbox::secretary::inbox;
use suzatary_inbox::secretary::inbox_event::{InboxEvent, Said};
use suzatary_inbox::secretary::responded::{Done, Responded, Tried};
use suzatary_inbox::secretary::tap_answer::TapAnswer;
use suzatary_store::store::Prodrome as _;
use suzatary_testkit::world::Fixed;
use suzatary_topics::secretary::tap_drawn::{Door, Here, Sealed, drawn};
use suzatary_topics::wire::topics::TapDrawn;

use super::executor::cases;
use super::inbox::{Memory, filed};

fn minute(n: usize) -> Datetime {
    Datetime::new(
        2026,
        9,
        28,
        9,
        u32::try_from(n).expect("a small number"),
        0,
        0,
    )
    .expect("an instant")
}

#[derive(Debug, Clone, Copy)]
enum Reply {
    /// Nothing left the box: the card can be tapped again.
    NotSent,
    Sent,
    Dismissed,
}

#[derive(Debug, Clone, Copy)]
enum Op {
    /// The owner taps; this device holds the tap and the box does not.
    Tap,
    /// The box takes every tap this device holds.
    Take,
    /// The box refuses the latest tap this device holds, for good.
    Refuse,
    /// The box answers the card.
    Respond(Reply),
}

#[derive(Debug, Clone, Copy)]
enum Box_ {
    Tap(usize),
    Reply(Reply),
}

/// What the replica holds.
#[derive(Debug, Default, Clone)]
struct Replica {
    taken: Vec<Box_>,
    unsent: Vec<usize>,
    refused: Vec<usize>,
    next: usize,
}

impl Replica {
    fn step(&mut self, op: Op) {
        match op {
            Op::Tap => {
                self.unsent.push(self.next);
                self.next += 1;
            }
            Op::Take => self.taken.extend(self.unsent.drain(..).map(Box_::Tap)),
            Op::Refuse => self.refused.extend(self.unsent.pop()),
            // The box's state register only climbs: nothing is written over a settled card.
            Op::Respond(reply) if !self.settled() => self.taken.push(Box_::Reply(reply)),
            Op::Respond(_) => {}
        }
    }

    fn settled(&self) -> bool {
        self.taken
            .iter()
            .any(|e| matches!(e, Box_::Reply(Reply::Sent | Reply::Dismissed)))
    }

    /// The card as a device holding this replica reads it: the objects it holds, built afresh.
    fn card(&self) -> TapDrawn {
        let store = Memory::default();
        let id = filed(&store, 0);
        let by = Actor::new("ada").expect("an actor");
        let append = |at: usize, said: Said| -> Hash {
            store
                .append(InboxEvent {
                    proposal: id.clone(),
                    at: minute(at),
                    actor: by.clone(),
                    said,
                })
                .expect("appended")
        };
        let tap = |n: usize| append(n, Said::Tapped(answer(n, &id)));
        let mut tries = 0;
        for (at, event) in self.taken.iter().enumerate() {
            match event {
                Box_::Tap(n) => {
                    tap(*n);
                }
                Box_::Reply(reply) => {
                    tries += 1;
                    append(40 + at, Said::Responded(responded(*reply, tries)));
                }
            }
        }
        let unsent: BTreeSet<Hash> = self.unsent.iter().map(|n| tap(*n)).collect();
        let here = Here {
            unsent,
            own: (0..self.next)
                .map(|n| Sealed {
                    proposal: id.clone(),
                    name: Hash::new(format!("{n:064x}")).expect("a name"),
                    at: minute(n),
                    door: if self.refused.contains(&n) {
                        Door::Refused {
                            why: format!("refused {n}"),
                        }
                    } else {
                        Door::Open
                    },
                })
                .collect(),
        };
        let fold = inbox::fold(&store).expect("reads");
        drawn(fold.get(&id).expect("held"), &here)
    }

    /// Whether the newest tap this device sealed is one the box refused.
    fn newest_refused(&self) -> bool {
        self.next > 0 && self.refused.contains(&(self.next - 1))
    }

    /// The line the plan's table (§3) gives, from what the replica holds and nothing else.
    fn expected(&self) -> &'static str {
        if self.settled() {
            return "quiet";
        }
        if self.newest_refused() {
            return "refused";
        }
        let after = self
            .taken
            .iter()
            .rposition(|e| matches!(e, Box_::Reply(_)))
            .map_or(0, |at| at + 1);
        let held = self.taken[after..].iter().filter_map(|e| match e {
            Box_::Tap(n) => Some((*n, "at_box")),
            Box_::Reply(_) => None,
        });
        let unsent = self.unsent.iter().map(|n| (*n, "held"));
        held.chain(unsent)
            .max_by_key(|(n, _)| *n)
            .map_or("quiet", |(_, line)| line)
    }
}

/// The constructor the `n`th tap is, in turn: what a card says of a tap does not depend on which
/// of them the owner made.
fn answer(n: usize, card: &inbox::ProposalId) -> TapAnswer {
    let note = String::new();
    match n % 4 {
        0 => TapAnswer::Perform {
            note,
            always: false,
        },
        1 => TapAnswer::Value {
            note,
            sealed: CardKey::draw(&Fixed(3))
                .expect("a key")
                .public()
                .seal(card, &Secret::new("a value"), &Fixed(5))
                .expect("sealed"),
        },
        2 => TapAnswer::Endorse {
            note,
            key: prodrome_dag::sign::Secret::new(&"1".repeat(64))
                .expect("a seed")
                .public(),
            signature: Signature::new("ab".repeat(64)).expect("a signature"),
        },
        _ => TapAnswer::Fix,
    }
}

fn responded(reply: Reply, attempt: u32) -> Responded {
    match reply {
        Reply::NotSent => Responded::Tried {
            attempt,
            tried: Tried::NotSent {
                reason: "no network".to_owned(),
            },
        },
        Reply::Sent => Responded::Done(Done::Sent {
            recipients: vec!["mira@example.com".to_owned()],
            message_id: "<e@example.com>".to_owned(),
        }),
        Reply::Dismissed => Responded::Dismissed {
            reason: "no".to_owned(),
        },
    }
}

fn ops() -> impl Strategy<Value = Vec<Op>> {
    let reply = prop_oneof![
        Just(Reply::NotSent),
        Just(Reply::Sent),
        Just(Reply::Dismissed)
    ];
    let op = prop_oneof![
        4 => Just(Op::Tap),
        3 => Just(Op::Take),
        2 => Just(Op::Refuse),
        2 => reply.prop_map(Op::Respond),
    ];
    prop::collection::vec(op, 0..14)
}

/// Where a drawn line may go as the replica grows with no new tap: forward, or to a refusal, or
/// to nothing where a response settles the card.
fn may_follow(was: &TapDrawn, now: &TapDrawn) -> bool {
    use TapDrawn::{AtBox, Held, Quiet, Refused};
    match was {
        Quiet {} => matches!(now, Quiet {}),
        Held { at } => match now {
            Held { at: then } | AtBox { at: then } => at == then,
            Refused { .. } | Quiet {} => true,
        },
        AtBox { at } => match now {
            AtBox { at: then } => at == then,
            Quiet {} => true,
            Held { .. } | Refused { .. } => false,
        },
        Refused { at, why } => match now {
            Refused {
                at: then,
                why: said,
            } => at == then && why == said,
            Quiet {} => true,
            Held { .. } | AtBox { .. } => false,
        },
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(cases()))]

    /// Law 5: the line is a function of the objects held (a second device holding the same
    /// ones draws it alike), is what the plan's table says of them, reads nothing once a
    /// response settles the card, and only moves forward as the replica grows, a new tap aside.
    #[test]
    fn a_card_draws_only_what_the_replica_holds(ops in ops()) {
        let mut replica = Replica::default();
        let mut was = replica.card();
        prop_assert_eq!(&was, &TapDrawn::Quiet {});
        for op in ops {
            replica.step(op);
            let now = replica.card();
            prop_assert_eq!(&now, &replica.clone().card(), "another device reads the same line");
            prop_assert_eq!(kind(&now), replica.expected(), "after {:?}", op);
            if !matches!(op, Op::Tap) {
                prop_assert!(may_follow(&was, &now), "{was:?} then {now:?} after {op:?}");
            }
            was = now;
        }
    }

    /// Law 4: a tap the box refused is drawn with its words, on every device holding the
    /// replica and after any reload, for as long as it is the newest tap the person made and
    /// no response settles the card.
    #[test]
    fn a_refusal_is_drawn_until_the_person_acts(ops in ops()) {
        let mut replica = Replica::default();
        for op in ops {
            replica.step(op);
            let stands = !replica.settled() && replica.newest_refused();
            let line = replica.card();
            prop_assert_eq!(matches!(line, TapDrawn::Refused { .. }), stands, "{:?} after {:?}", line, op);
        }
    }
}

fn kind(line: &TapDrawn) -> &'static str {
    match line {
        TapDrawn::Quiet {} => "quiet",
        TapDrawn::Held { .. } => "held",
        TapDrawn::AtBox { .. } => "at_box",
        TapDrawn::Refused { .. } => "refused",
    }
}
