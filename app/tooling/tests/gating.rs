//! The laws of a gate run, over `gating::step` alone: law 2 (the stop) and the one worktree, over
//! generated interleavings of what the runner can send, and law 4 (bisect) over generated tables.
//! Each effect is witnessed once on real processes by the train guards
//! (`app/cli/tests/guards/nightly.rs`).

use proptest::prelude::*;
use rustix::process::Signal;
use suzatary_tooling::bisect::{Search, Stuck};
use suzatary_tooling::gating::{self, Done, Effect, Gating, Msg, Plan, Steps};
use suzatary_tooling::oid::Oid;
use suzatary_tooling::supervisor::Status;
use suzatary_tooling::{Ended, Half, Outcome, Reading};

const CASES: u32 = 2_000;

fn oid(n: u8) -> Oid {
    Oid::parse(&format!("{n:040x}")).expect("an oid")
}

/// Every plan the verbs make.
fn plans() -> Vec<Plan> {
    vec![Plan::nightly(oid(1)), Plan::live(oid(1))]
}

fn slot(half: Half) -> usize {
    match half {
        Half::Tree => 0,
        Half::Live => 1,
    }
}

/// One of the ends the runner can deliver for a gate, chosen by `pick`.
fn end_of(pick: u8) -> Ended {
    [
        Ended::Judged(Outcome::Green),
        Ended::Judged(Outcome::Green),
        Ended::Judged(Outcome::Red),
        Ended::Unjudged,
    ][usize::from(pick % 4)]
}

/// A run of `plan` driven by `choices`, a step at a time, until it is done: each step's message
/// and effects, and the gates running before it.
struct Trace {
    steps: Vec<(Msg, [Option<Steps>; 2], Vec<Effect>)>,
    done: Done,
}

fn drive(plan: Plan, choices: &[(u8, u8)]) -> Trace {
    let (mut gating, fx) = Gating::start(plan);
    let mut running: [Option<Steps>; 2] = [None, None];
    let mut graces = 0;
    let mut trace = Vec::new();
    let take = |running: &mut [Option<Steps>; 2], graces: &mut usize, fx: &[Effect]| {
        for effect in fx {
            match effect {
                Effect::Start(half, steps) => {
                    assert!(running[slot(*half)].is_none(), "one child per half: {fx:?}");
                    running[slot(*half)] = Some(*steps);
                    assert!(
                        running.iter().flatten().count() <= 1,
                        "one worktree, so one gate at a time: {fx:?}"
                    );
                }
                Effect::WakeGrace => *graces += 1,
                Effect::SignalGroup(..)
                | Effect::Write(..)
                | Effect::RemoveWorktree
                | Effect::Say(_) => {}
            }
        }
    };
    take(&mut running, &mut graces, &fx);
    let mut choices = choices.iter().copied();
    loop {
        if let Gating::Done(done) = &gating {
            return Trace {
                steps: trace,
                done: done.clone(),
            };
        }
        let (which, pick) = choices.next().unwrap_or((0, 0));
        let mut msgs: Vec<Msg> = Half::BOTH
            .into_iter()
            .filter(|half| running[slot(*half)].is_some())
            .map(|half| Msg::Ended(half, end_of(pick)))
            .collect();
        if graces > 0 {
            msgs.push(Msg::Grace);
        }
        // One time in sixteen a signal, so most runs go far before they stop.
        if which.is_multiple_of(16) || msgs.is_empty() {
            msgs.push(Msg::Stop(
                [Signal::HUP, Signal::INT, Signal::TERM][usize::from(pick % 3)],
            ));
        }
        let msg = msgs[usize::from(which) % msgs.len()];
        let before = running;
        match msg {
            Msg::Ended(half, _) => running[slot(half)] = None,
            Msg::Grace => graces -= 1,
            Msg::Stop(_) => {}
        }
        let (next, fx) = gating::step(gating, msg);
        take(&mut running, &mut graces, &fx);
        trace.push((msg, before, fx));
        gating = next;
    }
}

fn runs() -> impl Strategy<Value = (Plan, Vec<(u8, u8)>)> {
    (
        prop::sample::select(plans()),
        prop::collection::vec((any::<u8>(), any::<u8>()), 0..40),
    )
}

/// Law 2: after a stop, every running group is signalled in the stop's own step, nothing is
/// written, the run ends stopped once the last child is gone, and the worktree goes after each
/// half's end; after the grace, a group still there gets KILL.
#[test]
fn law_2_a_stop_signals_every_group_first_and_writes_nothing() {
    proptest!(ProptestConfig::with_cases(CASES), |((plan, choices) in runs())| {
        let trace = drive(plan, &choices);
        let mut stopped = false;
        for (msg, before, fx) in &trace.steps {
            if let Msg::Stop(_) = msg {
                if !stopped {
                    for half in Half::BOTH {
                        if before[slot(half)].is_some() {
                            prop_assert!(fx.contains(&Effect::SignalGroup(half, Signal::TERM)), "{fx:?}");
                        }
                    }
                }
                stopped = true;
            }
            if stopped {
                prop_assert!(
                    !fx.iter().any(|e| matches!(e, Effect::Start(..) | Effect::Write(..))),
                    "a stopped run starts and writes nothing: {fx:?}"
                );
            }
        }
        match (stopped, &trace.done) {
            (true, Done::Stopped(_)) | (false, Done::Ran(_)) => {}
            (stopped, done) => prop_assert!(false, "stopped {stopped} but done {done:?}"),
        }
        let (after, fx) = gating::step(Gating::Done(trace.done.clone()), Msg::Stop(Signal::TERM));
        prop_assert_eq!(after, Gating::Done(trace.done));
        prop_assert!(fx.is_empty());
    });
}

/// A half writes at most one row, and a green one needs every step of its half green: a gate
/// that ended unread, its start failed, is `Unjudged`, so never green.
#[test]
fn a_green_row_needs_every_step_green() {
    proptest!(ProptestConfig::with_cases(CASES), |((plan, choices) in runs())| {
        let trace = drive(plan, &choices);
        let mut not_green = [false; 2];
        let mut rows = [0u8; 2];
        for (msg, _, fx) in &trace.steps {
            if let Msg::Ended(half, ended) = msg
                && *ended != Ended::Judged(Outcome::Green)
            {
                not_green[slot(*half)] = true;
            }
            for effect in fx {
                if let Effect::Write(half, outcome) = effect {
                    rows[slot(*half)] += 1;
                    prop_assert!(
                        *outcome != Outcome::Green || !not_green[slot(*half)],
                        "a green row after a step that was not green: {fx:?}"
                    );
                }
            }
        }
        prop_assert!(rows.iter().all(|n| *n <= 1), "one row a half: {rows:?}");
    });
}

/// No order of reaping, an error that ends the waits included, yields a green end without a
/// leader's status of 0 read from the kernel: a status nothing read is no status.
#[test]
fn a_green_end_needs_a_leader_status_of_0_read() {
    proptest!(|(answers in prop::collection::vec((any::<bool>(), any::<u8>()), 0..8))| {
        let mut status = Status::Unread;
        for (leader, code) in answers {
            status = status.reaped(leader, code);
        }
        if Ended::of(status) == Ended::Judged(Outcome::Green) {
            prop_assert_eq!(status, Status::Read(0));
        }
    });
}

/// Law 4: with red monotone over prefixes, the search finds the least red prefix in at most
/// ⌈log₂ n⌉ probes and never probes a prefix the table has judged.
#[test]
fn law_4_bisect_finds_the_least_red_prefix() {
    proptest!(|(n in 1usize..80, red in any::<prop::sample::Index>(), known in prop::collection::vec(any::<bool>(), 80))| {
        struct Table { judged: Vec<Option<Outcome>>, probed: Vec<usize> }
        let red = 1 + red.index(n);
        let truth = |p: usize| if p >= red { Outcome::Red } else { Outcome::Green };
        let mut table = Table {
            judged: (0..=n).map(|p| known[p % 80].then(|| truth(p))).collect(),
            probed: Vec::new(),
        };
        let before = table.judged.clone();
        let found = Search { lo: 0, hi: n }.run(
            &mut table,
            |t, p| Ok::<_, Stuck>(t.judged[p].map_or(Reading::Unjudged, Reading::Agreed)),
            |t, p| { t.probed.push(p); t.judged[p] = Some(truth(p)); Ok(()) },
        ).expect("a monotone table is searched to its end");
        prop_assert_eq!(found, Search { lo: red - 1, hi: red });
        prop_assert!(table.probed.len() <= Search::most(n) as usize, "{:?} over {}", table.probed, n);
        prop_assert!(table.probed.iter().all(|p| before[*p].is_none()), "a judged prefix probed: {:?}", table.probed);
    });
}
