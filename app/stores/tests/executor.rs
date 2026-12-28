//! The executor's laws over a script of the owner's taps and asks, passes, syncs, deaths, restarts
//! and restores, against a sink whose input shows each effect within its filing bound and a world
//! that shows each ask's effect: each effect is performed at most once (§8, law 1), and every
//! tapped card and every ask ends settled by exactly one response (law 2).
//!
//! The script covers taps and asks one after another on one box; two devices' side by side are
//! `two_yeses_side_by_side_perform_one_act`.

use std::collections::BTreeSet;
use std::time::Duration;

use prodrome_data::event::{Actor, Hash, canonical_envelope};
use prodrome_data::instant::{datetime_of, instant_of};
use prodrome_data::literal::Datetime;
use proptest::prelude::*;

use suzatary_base::reference::{MailHash, Reference};
use suzatary_inbox::secretary::acts::Act as Acts;
use suzatary_inbox::secretary::executor::{Act, Executor, Looked, MAIL_FILING};
use suzatary_inbox::secretary::inbox::{self, Object, ProposalId};
use suzatary_inbox::secretary::inbox_event::{InboxEvent, Said};
use suzatary_inbox::secretary::proposal::Proposal;
use suzatary_inbox::secretary::responded::{Done, Performed, Responded, Tried};
use suzatary_inbox::secretary::slot_consent::SlotConsent;
use suzatary_inbox::secretary::tap_answer::TapAnswer;
use suzatary_mail::mail::address::EmailAddress;
use suzatary_mail::mail::slot::Slot;
use suzatary_store::store::{Prodrome as _, Reads as _};
use suzatary_stores::asks::{self, Answer, Ask, AskEvent, Effect, Standing};
use suzatary_stores::stores::InMemory;

use super::inbox::{Memory, file, filed, now};

const PROPOSALS: usize = 2;
const ASKS: usize = 6;

type AskStore = InMemory<AskEvent>;

fn ask_of(n: usize) -> Ask {
    match n {
        0 => Ask::Forget {
            fact: suzatary_memory::secretary::memory::FactId(7),
        },
        1 => Ask::Retract {
            node: prodrome_data::event::Hash::new("ab".repeat(32)).expect("a name"),
        },
        2 => Ask::Register {
            platform: suzatary_signatures::devices::Platform::Android,
            token: suzatary_signatures::devices::PushToken::new("a-token").expect("a token"),
        },
        3 => Ask::Build {
            todo: "todo:life/reply".parse().expect("a ref"),
        },
        4 => Ask::CancelWatch {
            watch: suzatary_triage::mail::watch::WatchId::new("0123456789abcdef").expect("a watch"),
        },
        _ => Ask::Replace {
            handle: suzatary_stores::asks::SecretHandle::new("0123456789abcdef").expect("a handle"),
        },
    }
}

fn asker() -> Actor {
    Actor::new("ada").expect("an actor")
}

/// The effects the sink holds, each shown in its input from an instant on, and what the box has
/// read of that input. Each reading is named by when it began.
#[derive(Default)]
struct Sink {
    effects: Vec<(ProposalId, i64)>,
    /// The sync that runs.
    syncing: Option<i64>,
    /// The sync the box's report says brought everything.
    reported: Option<i64>,
    /// The instant the box's index reaches, which a new disk loses and the report may not.
    indexed: Option<i64>,
}

/// How a sync brings what the sink's input shows and the index lacks.
#[derive(Debug, Clone, Copy)]
enum Brings {
    /// All of it.
    Everything,
    /// The oldest so many of it, as a plugin does; the rest of its window is other mail.
    Oldest(usize),
}

impl Sink {
    fn sync_ends(&mut self, brings: Brings) {
        let Some(began) = self.syncing.take() else {
            return;
        };
        match brings {
            Brings::Everything => {
                self.reported = Some(began);
                self.indexed = Some(began);
            }
            Brings::Oldest(most) => {
                let mut lacked: Vec<i64> = (self.effects.iter().map(|(_, at)| *at))
                    .filter(|at| *at <= began && self.indexed.is_none_or(|reached| reached < *at))
                    .collect();
                lacked.sort_unstable();
                self.indexed = lacked.into_iter().take(most).next_back().or(self.indexed);
            }
        }
    }

    fn look(&self, object: &Object, moment: i64) -> Looked {
        let shown = self
            .effects
            .iter()
            .any(|(id, at)| *id == object.id && self.indexed.is_some_and(|began| *at <= began));
        if shown {
            Looked::Found(Reference::Mail {
                hash: MailHash::new("abcdef012345").expect("a hash"),
            })
        } else if self.reported.is_some_and(|began| began > moment) {
            Looked::Missing
        } else {
            Looked::Unread
        }
    }

    fn performed(&self, id: &ProposalId) -> usize {
        self.effects.iter().filter(|(held, _)| held == id).count()
    }
}

#[derive(Debug, Clone)]
enum Op {
    Tap(usize),
    /// The owner taps the card to connect what it lacks, which no card here does.
    Fix(usize),
    /// A tab asks: forget a fact, retract a summary, or register a push token.
    Ask(usize),
    /// The owner taps through the route, which performs only where the run's decision does.
    RouteTap(usize),
    Advance(i64),
    Pass,
    /// A pass whose first effect is handed to the sink and whose run dies before it answers.
    Die,
    /// A pass whose first effect is handed to the sink and whose answer the transport loses.
    Lose,
    /// A pass whose first effect the sink refuses.
    Refuse,
    SyncBegins,
    SyncEnds(Brings),
    Restart,
    /// The stores come back from a copy that holds no response and only the first `taps` taps.
    Restore {
        taps: usize,
        onto: Onto,
    },
    /// A device hands over the taps a restore lost.
    Arrive,
}

/// Where a restore puts the stores.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Onto {
    /// Under the run that lives.
    ThisRun,
    NewRun,
    /// A new run whose index is empty.
    NewDisk,
}

/// What happens to the first effect a pass hands to the sink.
#[derive(Clone, Copy)]
enum Fate {
    Answered,
    /// The run dies before it records the answer.
    Died,
    /// The transport loses the answer; the run lives on.
    Lost,
    /// The sink takes nothing and says so.
    Refused,
}

struct Sim {
    store: Memory,
    ids: Vec<ProposalId>,
    /// The cards the owner tapped and the answer of each tap, in the order of the taps. A tap's
    /// instant is its place here.
    taps: Vec<(usize, TapAnswer)>,
    /// The taps no store of the box holds, since a restore lost them.
    late: BTreeSet<usize>,
    executor: Executor,
    started: i64,
    clock: i64,
    sink: Sink,
    delays: Vec<i64>,
    asks: AskStore,
    /// Each asking a tab made: which ask, and the clock second it was made at.
    asked: Vec<(usize, i64)>,
    /// The effects the asks changed in the world, which outlives a restore of the stores.
    world: Vec<Ask>,
}

impl Sim {
    fn new(delays: Vec<i64>) -> Self {
        let store = Memory::default();
        let ids = (0..PROPOSALS).map(|n| filed(&store, n)).collect();
        Self {
            store,
            ids,
            taps: Vec::new(),
            late: BTreeSet::new(),
            executor: Executor::default(),
            started: 0,
            clock: 0,
            sink: Sink::default(),
            delays,
            asks: AskStore::default(),
            asked: Vec::new(),
            world: Vec::new(),
        }
    }

    /// A tab asks, and asks again once the last asking of that content is answered, as a person
    /// does who has read the answer. While it waits, asking again is no new asking.
    fn ask(&mut self, n: usize) {
        let held = asks::read(&self.asks.nodes().expect("reads"));
        if !asks::waits(&held, &ask_of(n)) {
            Self::write_ask(&self.asks, n, self.clock);
            self.asked.push((n, self.clock));
        }
    }

    /// Where the latest asking of the content `n` stands, as a page reads it.
    fn standing(&self, n: usize) -> Option<Standing> {
        let held = asks::read(&self.asks.nodes().expect("reads"));
        asks::latest(&held)
            .into_iter()
            .find(|held| held.ask == ask_of(n))
            .map(|held| held.standing.clone())
    }

    fn write_ask(store: &AskStore, n: usize, second: i64) {
        let second = u32::try_from(second).expect("a clock");
        let at = Datetime::new(
            2026,
            9,
            28,
            9 + second / 3600,
            second / 60 % 60,
            second % 60,
            0,
        )
        .expect("an instant");
        store
            .append(AskEvent::asked(ask_of(n), at, asker()))
            .expect("an ask is appended");
    }

    /// One pass over the asks; whether the run died before it answered.
    fn run_asks(&mut self, mut fate: Fate) -> bool {
        let held = asks::read(&self.asks.nodes().expect("reads"));
        let due = asks::due(&held, |held| {
            if self.world.contains(&held.ask) {
                Effect::Stands
            } else {
                Effect::Absent
            }
        });
        for (held, act) in &due.acts {
            let answer = match act {
                Act::Perform => {
                    self.world.push(held.ask.clone());
                    match std::mem::replace(&mut fate, Fate::Answered) {
                        Fate::Died => return true,
                        Fate::Lost => continue,
                        Fate::Answered | Fate::Refused => Answer::Done,
                    }
                }
                Act::Record(answer) => answer.clone(),
            };
            self.asks
                .append(AskEvent::answered(held.name, answer, now()))
                .expect("an answer is appended");
        }
        false
    }

    fn answered(&self, n: usize) -> Vec<Standing> {
        asks::read(&self.asks.nodes().expect("reads"))
            .into_iter()
            .filter(|held| held.ask == ask_of(n))
            .map(|held| held.standing)
            .collect()
    }

    fn tap(&mut self, n: usize) {
        self.answer(
            n,
            TapAnswer::Perform {
                note: String::new(),
                always: false,
            },
        );
    }

    fn answer(&mut self, n: usize, answer: TapAnswer) {
        self.taps.push((n, answer));
        self.write_tap(&self.store, self.taps.len() - 1);
    }

    fn write_tap(&self, store: &Memory, place: usize) {
        let (n, answer) = &self.taps[place];
        let micros = Duration::from_micros(u64::try_from(place).expect("few taps"));
        let at = datetime_of(instant_of(now()) + micros).expect("an instant");
        store
            .append(InboxEvent {
                proposal: self.ids[*n].clone(),
                at,
                actor: Actor::new("ada").expect("an actor"),
                said: Said::Tapped(answer.clone()),
            })
            .expect("a tap is appended");
    }

    fn restart(&mut self) {
        self.executor = Executor::default();
        self.started = self.clock;
    }

    fn restore(&mut self, taps: usize, onto: Onto) {
        let store = Memory::default();
        let ids: Vec<ProposalId> = (0..PROPOSALS).map(|n| filed(&store, n)).collect();
        assert_eq!(ids, self.ids, "an asking has one name");
        let kept = taps.min(self.taps.len());
        for place in 0..kept {
            self.write_tap(&store, place);
        }
        self.late = (kept..self.taps.len()).collect();
        self.store = store;
        self.asks = AskStore::default();
        for (n, second) in self.asked.clone() {
            Self::write_ask(&self.asks, n, second);
        }
        match onto {
            Onto::ThisRun => {}
            Onto::NewRun => self.restart(),
            Onto::NewDisk => {
                self.sink.indexed = None;
                self.sink.syncing = None;
                self.restart();
            }
        }
    }

    fn arrive(&mut self) {
        for place in std::mem::take(&mut self.late) {
            self.write_tap(&self.store, place);
        }
    }

    /// Time passes the filing bound, and a sync that began after it ends.
    fn read_past_the_bound(&mut self) {
        self.clock += MAIL_FILING.as_secs().cast_signed() + 1;
        self.sink.syncing = Some(self.clock);
        self.sink.sync_ends(Brings::Everything);
    }

    /// Whether a tap the inbox holds is still to be performed.
    fn waits(&self) -> bool {
        let fold = inbox::fold(&self.store).expect("reads");
        let due = self
            .executor
            .due(&fold, now(), self.elapsed(), |object, shown| {
                self.look(object, shown)
            });
        due.waiting || !due.acts.is_empty()
    }

    fn elapsed(&self) -> Duration {
        Duration::from_secs(u64::try_from(self.clock - self.started).expect("time"))
    }

    fn look(&self, object: &Object, shown: Duration) -> Looked {
        let moment = self.started + i64::try_from(shown.as_secs()).expect("seconds");
        self.sink.look(object, moment)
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
        let elapsed = self.elapsed();
        let due = self.executor.due(&fold, now(), elapsed, |object, shown| {
            self.look(object, shown)
        });
        let mut fate = fate;
        for (held, act) in due
            .acts
            .iter()
            .filter(|(held, _)| only.is_none_or(|id| *id == held.object.id))
        {
            let performed = match act {
                Act::Perform if matches!(held.tap.answer, TapAnswer::Fix) => {
                    self.executor.hand(held, elapsed);
                    Performed::Tried(Tried::NotSent {
                        reason: "this card lacks nothing a tap connects now".to_owned(),
                    })
                }
                Act::Perform => {
                    let fate = std::mem::replace(&mut fate, Fate::Answered);
                    self.executor.hand(held, elapsed);
                    match fate {
                        Fate::Refused => {}
                        Fate::Answered | Fate::Died | Fate::Lost => {
                            let delay = self.delays[self.sink.effects.len() % self.delays.len()];
                            self.sink
                                .effects
                                .push((held.object.id.clone(), self.clock + delay));
                        }
                    }
                    match fate {
                        Fate::Died => return true,
                        Fate::Lost => Performed::Unknown {
                            reason: "the transport lost the answer".to_owned(),
                        },
                        Fate::Refused => Performed::Tried(Tried::NotSent {
                            reason: "the server refused the message".to_owned(),
                        }),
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
            let after = inbox::fold(&self.store).expect("reads");
            self.executor
                .answered(held, after.get(&held.object.id).expect("held"));
        }
        only.is_none() && self.run_asks(fate)
    }

    fn step(&mut self, op: &Op) {
        match op {
            Op::Tap(n) => self.tap(*n),
            Op::Fix(n) => self.answer(*n, TapAnswer::Fix),
            Op::Ask(n) => self.ask(*n),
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
            Op::Refuse => {
                self.pass(Fate::Refused);
            }
            Op::SyncBegins => self.sink.syncing = Some(self.clock),
            Op::SyncEnds(brings) => self.sink.sync_ends(*brings),
            Op::Restart => self.restart(),
            Op::Restore { taps, onto } => self.restore(*taps, *onto),
            Op::Arrive => self.arrive(),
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

fn ops() -> impl Strategy<Value = Vec<Op>> {
    let op = prop_oneof![
        4 => (0..PROPOSALS).prop_map(Op::Tap),
        1 => (0..PROPOSALS).prop_map(Op::Fix),
        3 => (0..ASKS).prop_map(Op::Ask),
        3 => (0..PROPOSALS).prop_map(Op::RouteTap),
        3 => prop_oneof![0..=130_i64, 121..=130_i64].prop_map(Op::Advance),
        4 => Just(Op::Pass),
        2 => Just(Op::Die),
        2 => Just(Op::Lose),
        2 => Just(Op::Refuse),
        3 => Just(Op::SyncBegins),
        3 => prop_oneof![Just(Brings::Everything), (0..3_usize).prop_map(Brings::Oldest)]
            .prop_map(Op::SyncEnds),
        1 => Just(Op::Restart),
        2 => (0..4_usize, prop_oneof![Just(Onto::ThisRun), Just(Onto::NewRun), Just(Onto::NewDisk)])
            .prop_map(|(taps, onto)| Op::Restore { taps, onto }),
        2 => Just(Op::Arrive),
    ];
    prop::collection::vec(op, 0..80)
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
    /// performed twice, whatever the owner taps and in whatever order the taps arrive, whenever the
    /// run dies and however far the stores go back. Law 2: once the run has lived past the bound
    /// and a sync has read past it, each card whose effect was performed is settled by exactly one
    /// response, a card that was never refused is performed, and no tap is left. A tap to connect what
    /// a card lacks replaces an approval that still waits, so there the owner approves once more.
    #[test]
    fn an_effect_is_performed_at_most_once_and_every_tap_is_answered(
        ops in ops(),
        delays in prop::collection::vec(0..=MAIL_FILING.as_secs().cast_signed(), 1..4),
    ) {
        let mut sim = Sim::new(delays);
        for op in &ops {
            let before: Vec<Option<Standing>> = (0..ASKS).map(|n| sim.standing(n)).collect();
            sim.step(op);
            // A page's reading of an ask only moves forward: it holds an answer until the person asks again.
            if !matches!(op, Op::Restore { .. } | Op::Ask(_)) {
                for (n, was) in before.iter().enumerate() {
                    if let Some(was) = was.as_ref().filter(|was| **was != Standing::Waiting) {
                        let now = sim.standing(n);
                        prop_assert_eq!(now.as_ref(), Some(was), "ask {} moved after {:?}", n, op);
                    }
                }
            }
            for id in sim.ids.clone() {
                prop_assert!(sim.sink.performed(&id) <= 1, "{id} was performed twice after {op:?}");
            }
            for n in 0..ASKS {
                let performed = sim.world.iter().filter(|ask| **ask == ask_of(n)).count();
                prop_assert!(performed <= 1, "ask {n} was performed twice after {op:?}");
            }
        }
        sim.arrive();
        for n in 0..PROPOSALS {
            if sim.taps.iter().any(|(on, answer)| *on == n && matches!(answer, TapAnswer::Fix)) {
                sim.tap(n);
            }
        }
        sim.read_past_the_bound();
        sim.pass(Fate::Answered);
        prop_assert!(!sim.waits(), "a tap is left");
        let refused = ops.iter().any(|op| matches!(op, Op::Refuse));
        let tapped: BTreeSet<usize> = sim.taps.iter().map(|(n, _)| *n).collect();
        for n in 0..PROPOSALS {
            let id = sim.ids[n].clone();
            prop_assert!(sim.sink.performed(&id) <= 1);
            prop_assert_eq!(sim.settled(&id), sim.sink.performed(&id), "{}", id);
            prop_assert!(refused || sim.settled(&id) == usize::from(tapped.contains(&n)), "{id}");
        }
        for n in 0..ASKS {
            let answered = sim.answered(n);
            if sim.asked.iter().any(|(asked, _)| *asked == n) {
                prop_assert!(
                    answered.iter().all(|s| matches!(s, Standing::Answered(_))),
                    "ask {n} reads {answered:?}"
                );
                prop_assert!(matches!(sim.standing(n), Some(Standing::Answered(_))));
            } else {
                prop_assert!(answered.is_empty());
                prop_assert_eq!(sim.standing(n), None);
            }
        }
    }
}

/// A restart that holds a tap whose effect an earlier run handed to the sink reads the sink first
/// and answers with what it finds; with nothing found it performs once.
#[test]
fn a_restart_holding_a_tap_looks_before_it_performs() {
    let mut sim = Sim::new(vec![90]);
    sim.read_past_the_bound();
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
    sim.read_past_the_bound();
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
    sim.read_past_the_bound();
    sim.pass(Fate::Answered);
    assert_eq!(
        sim.sink.performed(&sim.ids[1]),
        1,
        "a look that finds nothing performs"
    );
}

/// A device can hand over one asking twice, as after an update of its journal: the second object of
/// it rests on the box's answer, and the ask still reads as answered, so nothing is performed again.
#[test]
fn an_asking_handed_over_again_keeps_its_answer() {
    for n in 0..ASKS {
        let store = AskStore::default();
        let asked = AskEvent::asked(ask_of(n), now(), asker());
        store.append(asked.clone()).expect("an ask is appended");
        let name = AskEvent::name_of(&ask_of(n), now(), &asker());
        store
            .append(AskEvent::answered(name, Answer::Done, now()))
            .expect("an answer is appended");
        store.append(asked).expect("the asking is appended again");
        let nodes = store.nodes().expect("reads");
        assert_eq!(nodes.len(), 3, "the second asking is an object of its own");
        let held = asks::read(&nodes);
        let standings: Vec<&Standing> = held.iter().map(|held| &held.standing).collect();
        assert_eq!(standings, [&Standing::Answered(Answer::Done)], "ask {n}");
        assert!(
            asks::due(&held, |_| Effect::Absent).acts.is_empty(),
            "ask {n}"
        );
    }
}

/// The bound alone is not enough: the index has to have read the account since.
#[test]
fn a_mail_waits_for_a_sync_that_began_past_the_bound() {
    let mut sim = Sim::new(vec![0]);
    sim.tap(0);
    sim.sink.syncing = Some(sim.clock);
    sim.clock += 2 * i64::try_from(MAIL_FILING.as_secs()).expect("seconds");
    sim.sink.sync_ends(Brings::Everything);
    sim.pass(Fate::Answered);
    assert_eq!(sim.sink.performed(&sim.ids[0]), 0);
    assert!(sim.waits());
    sim.sink.syncing = Some(sim.clock);
    sim.sink.sync_ends(Brings::Everything);
    sim.pass(Fate::Answered);
    assert_eq!(sim.sink.performed(&sim.ids[0]), 1);
}

/// A mail the server refused has not gone, so the next tap sends it at once.
#[test]
fn a_tap_after_a_refusal_waits_for_no_second_bound() {
    let mut sim = Sim::new(vec![0]);
    sim.read_past_the_bound();
    sim.tap(0);
    sim.pass(Fate::Refused);
    assert_eq!(sim.sink.performed(&sim.ids[0]), 0);
    sim.tap(0);
    sim.pass(Fate::Answered);
    assert_eq!(sim.sink.performed(&sim.ids[0]), 1);
}

/// A dismissal sends nothing, so an account that never syncs does not hold it, and a mail that
/// still waits is not sent after it.
#[test]
fn a_dismissal_waits_for_no_sync_and_goes_before_the_mail() {
    let mut sim = Sim::new(vec![0]);
    sim.tap(0);
    let reason = "not now".to_owned();
    sim.answer(0, TapAnswer::Dismiss { reason });
    let fold = inbox::fold(&sim.store).expect("reads");
    let early = sim
        .executor
        .due(&fold, now(), sim.elapsed(), |object, shown| {
            sim.look(object, shown)
        });
    assert!(early.acts.is_empty(), "the mail may still show");
    sim.clock += i64::try_from(MAIL_FILING.as_secs()).expect("seconds");
    let fold = inbox::fold(&sim.store).expect("reads");
    let due = sim
        .executor
        .due(&fold, now(), sim.elapsed(), |object, shown| {
            sim.look(object, shown)
        });
    let [(held, Act::Perform)] = due.acts.as_slice() else {
        panic!("one act is due: {:?}", due.acts);
    };
    assert!(matches!(held.tap.answer, TapAnswer::Dismiss { .. }));
}

/// Two devices say yes to one card, neither having seen the other: one act is performed, also for
/// an act that no look finds.
#[test]
fn two_yeses_side_by_side_perform_one_act() {
    let mut sim = Sim::new(vec![0]);
    let sign_in = Proposal::Act(Acts::Consent(SlotConsent {
        slot: Slot::Imap,
        account: EmailAddress::new("ada@example.com").expect("an address"),
    }));
    sim.ids.push(file(&sim.store, PROPOSALS, sign_in));
    let phone = Memory::default();
    phone.accept(&prints(&sim.store)).expect("holds the card");
    sim.tap(PROPOSALS);
    sim.taps.push(sim.taps[0].clone());
    sim.write_tap(&phone, 1);
    sim.store.accept(&prints(&phone)).expect("takes the tap");
    let fold = inbox::fold(&sim.store).expect("reads");
    assert_eq!(fold.get(&sim.ids[PROPOSALS]).expect("held").taps.len(), 2);
    sim.pass(Fate::Answered);
    assert!(!sim.waits(), "one response answers both");
    assert_eq!(sim.sink.performed(&sim.ids[PROPOSALS]), 1);
}

fn prints(store: &Memory) -> Vec<(Hash, String)> {
    let objects = store.objects().expect("reads");
    let print = |(name, object)| (name, canonical_envelope(&object));
    objects.into_iter().map(print).collect()
}

/// A tap that sends nothing says nothing of a mail this run sent before the stores went back.
#[test]
fn a_fix_forgets_no_mail_this_run_sent() {
    let mut sim = Sim::new(vec![90]);
    sim.read_past_the_bound();
    sim.tap(0);
    sim.pass(Fate::Answered);
    sim.restore(0, Onto::ThisRun);
    sim.answer(0, TapAnswer::Fix);
    sim.clock += i64::try_from(MAIL_FILING.as_secs()).expect("seconds");
    sim.pass(Fate::Answered);
    sim.tap(0);
    sim.pass(Fate::Answered);
    assert_eq!(sim.sink.performed(&sim.ids[0]), 1);
}

/// The route's tap after a restart reaches the sink only through the run's decision: the
/// counterexample `[Tap, Die, Restart, RouteTap]` sends once.
#[test]
fn a_route_tap_after_a_dead_run_waits_for_the_look() {
    let mut sim = Sim::new(vec![90]);
    sim.read_past_the_bound();
    sim.tap(0);
    assert!(sim.pass(Fate::Died));
    sim.restart();
    sim.route_tap(0);
    assert_eq!(
        sim.sink.performed(&sim.ids[0]),
        1,
        "the route performs nothing before the look"
    );
    sim.read_past_the_bound();
    sim.pass(Fate::Answered);
    assert_eq!(sim.sink.performed(&sim.ids[0]), 1);
}
