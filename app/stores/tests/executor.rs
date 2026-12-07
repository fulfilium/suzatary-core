//! The executor's laws over a script of the owner's taps, passes, deaths, restarts and restores,
//! against a sink whose input shows each effect within its filing bound: each effect is performed
//! at most once (§8, law 1), and every tapped card ends settled by exactly one response (law 2).
//!
//! The script covers taps one after another on one box; two devices' taps that are concurrent
//! need a replica and are the door's law, not this one's.

use std::collections::BTreeSet;
use std::time::Duration;

use prodrome_data::event::Actor;
use proptest::prelude::*;

use suzatary_base::reference::{MailHash, Reference};
use suzatary_inbox::secretary::executor::{Act, Executor, Looked, MAIL_FILING};
use suzatary_inbox::secretary::inbox::{self, Object, ProposalId};
use suzatary_inbox::secretary::inbox_event::{InboxEvent, Said};
use suzatary_inbox::secretary::responded::{Done, Performed, Responded};
use suzatary_inbox::secretary::tap_answer::TapAnswer;
use suzatary_store::store::Prodrome as _;

use super::inbox::{Memory, filed, now};

const PROPOSALS: usize = 2;

/// The effects the sink holds, each shown in its input from an instant on.
#[derive(Default)]
struct Sink {
    effects: Vec<(ProposalId, i64)>,
}

impl Sink {
    fn look(&self, object: &Object, clock: i64) -> Looked {
        let shown = self
            .effects
            .iter()
            .any(|(id, at)| *id == object.id && *at <= clock);
        if shown {
            Looked::Found(Reference::Mail {
                hash: MailHash::new("abcdef012345").expect("a hash"),
            })
        } else {
            Looked::Missing
        }
    }

    fn performed(&self, id: &ProposalId) -> usize {
        self.effects.iter().filter(|(held, _)| held == id).count()
    }
}

#[derive(Debug, Clone)]
enum Op {
    Tap(usize),
    /// The owner taps through the route, which performs only where the run's decision does.
    RouteTap(usize),
    Advance(i64),
    Pass,
    /// A pass whose first effect is handed to the sink and whose run dies before it answers.
    Die,
    /// A pass whose first effect is handed to the sink and whose answer the transport loses.
    Lose,
    Restart,
    /// The store comes back with the asks and the taps but none of the responses.
    Restore,
}

/// What happens to the first effect a pass hands to the sink.
#[derive(Clone, Copy)]
enum Fate {
    Answered,
    /// The run dies before it records the answer.
    Died,
    /// The transport loses the answer; the run lives on.
    Lost,
}

struct Sim {
    store: Memory,
    ids: Vec<ProposalId>,
    taps: Vec<usize>,
    executor: Executor,
    started: i64,
    clock: i64,
    sink: Sink,
    delays: Vec<i64>,
}

impl Sim {
    fn new(delays: Vec<i64>) -> Self {
        let store = Memory::default();
        let ids = (0..PROPOSALS).map(|n| filed(&store, n)).collect();
        let executor = Executor::start(&inbox::fold(&store).expect("reads"));
        Self {
            store,
            ids,
            taps: Vec::new(),
            executor,
            started: 0,
            clock: 0,
            sink: Sink::default(),
            delays,
        }
    }

    fn tap(&mut self, n: usize) {
        self.write_tap(&self.store, n);
        self.taps.push(n);
    }

    fn write_tap(&self, store: &Memory, n: usize) {
        store
            .append(InboxEvent {
                proposal: self.ids[n].clone(),
                at: now(),
                actor: Actor::new("ada").expect("an actor"),
                said: Said::Tapped(TapAnswer::Perform {
                    note: String::new(),
                    always: false,
                }),
            })
            .expect("a tap is appended");
    }

    fn restart(&mut self) {
        self.executor = Executor::start(&inbox::fold(&self.store).expect("reads"));
        self.started = self.clock;
    }

    fn restore(&mut self) {
        let store = Memory::default();
        let ids: Vec<ProposalId> = (0..PROPOSALS).map(|n| filed(&store, n)).collect();
        assert_eq!(ids, self.ids, "an asking has one name");
        for n in self.taps.clone() {
            self.write_tap(&store, n);
        }
        self.store = store;
        self.restart();
    }

    /// One pass of the executor; whether the run died before it answered.
    fn pass(&mut self, fate: Fate) -> bool {
        self.run(fate, None)
    }

    /// The route's tap: written, then performed only where the run's decision for that card
    /// performs, as `State::gate` asks it.
    fn route_tap(&mut self, n: usize) {
        self.tap(n);
        let id = self.ids[n].clone();
        self.run(Fate::Answered, Some(&id));
    }

    /// What the run decides, for every card or for `only`; whether it died before it answered.
    fn run(&mut self, fate: Fate, only: Option<&ProposalId>) -> bool {
        let fold = inbox::fold(&self.store).expect("reads");
        let elapsed = Duration::from_secs(u64::try_from(self.clock - self.started).expect("time"));
        let due = self.executor.due(&fold, now(), elapsed, |object| {
            self.sink.look(object, self.clock)
        });
        let mut fate = fate;
        for (held, act) in due
            .acts
            .iter()
            .filter(|(held, _)| only.is_none_or(|id| *id == held.object.id))
        {
            let performed = match act {
                Act::Perform => {
                    let delay = self.delays[self.sink.effects.len() % self.delays.len()];
                    self.sink
                        .effects
                        .push((held.object.id.clone(), self.clock + delay));
                    self.executor.performed(
                        held.object,
                        Duration::from_secs(
                            u64::try_from(self.clock - self.started).expect("time"),
                        ),
                    );
                    match std::mem::replace(&mut fate, Fate::Answered) {
                        Fate::Died => return true,
                        Fate::Lost => Performed::Unknown {
                            reason: "the transport lost the answer".to_owned(),
                        },
                        Fate::Answered => Performed::Done(Done::Sent {
                            recipients: vec!["mira@example.com".to_owned()],
                            message_id: "<e@example.com>".to_owned(),
                        }),
                    }
                }
                Act::Record(done) => Performed::Done(done.clone()),
            };
            inbox::submit(
                &self.store,
                &held.object.id,
                &held.tap.actor,
                now(),
                performed,
            )
            .expect("an outcome is recorded");
        }
        false
    }

    fn step(&mut self, op: &Op) {
        match op {
            Op::Tap(n) => self.tap(*n),
            Op::RouteTap(n) => self.route_tap(*n),
            Op::Advance(secs) => self.clock += secs,
            Op::Pass => {
                self.pass(Fate::Answered);
            }
            Op::Die => {
                if self.pass(Fate::Died) {
                    self.restart();
                }
            }
            Op::Lose => {
                self.pass(Fate::Lost);
            }
            Op::Restart => self.restart(),
            Op::Restore => self.restore(),
        }
    }

    fn settled(&self, id: &ProposalId) -> usize {
        let fold = inbox::fold(&self.store).expect("reads");
        fold.get(id)
            .expect("held")
            .responses
            .iter()
            .filter(|response| {
                matches!(
                    response,
                    Responded::Done(Done::Sent { .. } | Done::Found { .. })
                )
            })
            .count()
    }
}

/// A check of Sent is performed on a card that reads as a send that may have gone, and on no other.
#[test]
fn a_check_is_performed_only_on_a_send_that_may_have_gone() {
    let due = |gone: bool| {
        let store = Memory::default();
        let id = filed(&store, 0);
        if gone {
            inbox::submit(
                &store,
                &id,
                &Actor::new("ada").expect("an actor"),
                now(),
                Performed::Done(Done::MayHaveGone {
                    reason: "no answer".to_owned(),
                }),
            )
            .expect("recorded");
        }
        store
            .append(InboxEvent {
                proposal: id,
                at: now(),
                actor: Actor::new("ada").expect("an actor"),
                said: Said::Tapped(TapAnswer::Check),
            })
            .expect("a tap is appended");
        let fold = inbox::fold(&store).expect("reads");
        let executor = Executor::start(&fold);
        let due = executor.due(&fold, now(), MAIL_FILING, |_| Looked::Missing);
        due.acts.len()
    };
    assert_eq!(due(true), 1, "a send that may have gone is checked");
    assert_eq!(due(false), 0, "a card that stands has nothing to check");
}

fn ops() -> impl Strategy<Value = Vec<Op>> {
    let op = prop_oneof![
        4 => (0..PROPOSALS).prop_map(Op::Tap),
        3 => (0..PROPOSALS).prop_map(Op::RouteTap),
        3 => (0..=130_i64).prop_map(Op::Advance),
        4 => Just(Op::Pass),
        2 => Just(Op::Die),
        2 => Just(Op::Lose),
        1 => Just(Op::Restart),
        1 => Just(Op::Restore),
    ];
    prop::collection::vec(op, 0..40)
}

pub(crate) fn cases() -> u32 {
    std::env::var("PROPTEST_CASES")
        .ok()
        .and_then(|text| text.parse().ok())
        .unwrap_or(48)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(cases()))]

    /// Law 1: with a sink that shows each effect within the filing bound, no proposal's effect is
    /// performed twice, whatever the owner taps, whenever the run dies and however the store
    /// comes back. Law 2: once the run has lived past the bound, each tapped card is settled by
    /// exactly one response and no tap on a card that can be performed is left.
    #[test]
    fn an_effect_is_performed_at_most_once_and_every_tap_is_answered(
        ops in ops(),
        delays in prop::collection::vec(0..=MAIL_FILING.as_secs().cast_signed(), 1..4),
    ) {
        let mut sim = Sim::new(delays);
        for op in &ops {
            sim.step(op);
            for id in sim.ids.clone() {
                prop_assert!(sim.sink.performed(&id) <= 1, "{id} was performed twice after {op:?}");
            }
        }
        sim.clock += 2 * MAIL_FILING.as_secs().cast_signed();
        sim.pass(Fate::Answered);
        sim.pass(Fate::Answered);
        let tapped: BTreeSet<usize> = sim.taps.iter().copied().collect();
        for n in 0..PROPOSALS {
            let id = sim.ids[n].clone();
            prop_assert!(sim.sink.performed(&id) <= 1);
            prop_assert_eq!(sim.settled(&id), usize::from(tapped.contains(&n)), "{}", id);
        }
    }
}

/// A restart that holds a tap whose effect an earlier run handed to the sink reads the sink first
/// and answers with what it finds; with nothing found it performs once.
#[test]
fn a_restart_holding_a_tap_looks_before_it_performs() {
    let mut sim = Sim::new(vec![90]);
    sim.tap(0);
    assert!(
        sim.pass(Fate::Died),
        "the run dies after the sink took the effect"
    );
    sim.restart();
    sim.tap(0);
    sim.pass(Fate::Answered);
    assert_eq!(
        sim.sink.performed(&sim.ids[0]),
        1,
        "nothing is performed before the look"
    );
    sim.clock += i64::try_from(MAIL_FILING.as_secs()).expect("seconds");
    sim.pass(Fate::Answered);
    assert_eq!(sim.sink.performed(&sim.ids[0]), 1);
    let fold = inbox::fold(&sim.store).expect("reads");
    assert!(matches!(
        fold.get(&sim.ids[0])
            .expect("held")
            .reading
            .shown()
            .map(|a| &a.response),
        Some(Responded::Done(Done::Found { .. }))
    ));

    let mut sim = Sim::new(vec![0]);
    sim.tap(1);
    sim.restart();
    sim.clock += i64::try_from(MAIL_FILING.as_secs()).expect("seconds");
    sim.pass(Fate::Answered);
    assert_eq!(
        sim.sink.performed(&sim.ids[1]),
        1,
        "a look that finds nothing performs"
    );
}

/// The route's tap after a restart reaches the sink only through the run's decision: the
/// counterexample `[Tap, Die, Restart, RouteTap]` sends once.
#[test]
fn a_route_tap_after_a_dead_run_waits_for_the_look() {
    let mut sim = Sim::new(vec![90]);
    sim.tap(0);
    assert!(sim.pass(Fate::Died));
    sim.restart();
    sim.route_tap(0);
    assert_eq!(
        sim.sink.performed(&sim.ids[0]),
        1,
        "the route performs nothing before the look"
    );
    sim.clock += i64::try_from(MAIL_FILING.as_secs()).expect("seconds");
    sim.pass(Fate::Answered);
    assert_eq!(sim.sink.performed(&sim.ids[0]), 1);
}
