//! A gate run as a pure machine: [`step`] takes one message and says what the runner does next.
//! A run's meaning is the rows it writes; a stopped run writes none.

use crate::oid::Oid;
use crate::{Ended, Half, Outcome};
use rustix::process::Signal;

pub const LIVE_EARLY: &str = "live,live-all,live-guards,public-project,public-check";
pub const LIVE_AFTER: &str = "web-live,pages-live,deploy-build,push-dry";

/// Which of a half's gate steps one run of `merge-gate.sh` runs.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Steps {
    All,
    Named(&'static str),
}

/// One run of `merge-gate.sh` for a half, and the other half's step that ends before it starts.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Step {
    pub steps: Steps,
    pub after: Option<usize>,
}

/// What a half's red step does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OnRed {
    /// A red or silent step ends its half.
    Stop,
    /// Every step runs whatever an earlier one found, red over silent over green (the nightly).
    GoOn,
}

/// What a gate run does, as data.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Plan {
    /// The commit gated, named in what the run says.
    pub commit: Oid,
    pub tree: Vec<Step>,
    pub live: Vec<Step>,
    pub on_red: OnRed,
}

fn now(steps: Steps) -> Step {
    Step { steps, after: None }
}

impl Plan {
    /// Both halves on the box, the live half after the tree half (the nightly).
    #[must_use]
    pub fn nightly(commit: Oid) -> Plan {
        Plan {
            commit,
            tree: vec![now(Steps::All)],
            live: vec![Step {
                steps: Steps::All,
                after: Some(0),
            }],
            on_red: OnRed::GoOn,
        }
    }

    /// The live half of a merge queue's head (`live`): the steps in two runs, so a green early
    /// run can start the builds the later one needs.
    #[must_use]
    pub fn live(commit: Oid) -> Plan {
        Plan {
            commit,
            tree: Vec::new(),
            live: vec![now(Steps::Named(LIVE_EARLY)), now(Steps::Named(LIVE_AFTER))],
            on_red: OnRed::Stop,
        }
    }

    fn steps(&self, half: Half) -> &[Step] {
        match half {
            Half::Tree => &self.tree,
            Half::Live => &self.live,
        }
    }
}

/// What a supervisor alarm is for: the poller's wait between polls, or the time a signalled group
/// has before KILL.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Alarm {
    Poll,
    Grace,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Msg {
    /// A half's run of the gate is gone, every process of its group.
    Ended(Half, Ended),
    /// The time a signalled group has before KILL has passed.
    Grace,
    Stop(Signal),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Effect {
    Start(Half, Steps),
    SignalGroup(Half, Signal),
    /// Wake after the grace a signalled group has.
    WakeGrace,
    Write(Half, Outcome),
    RemoveWorktree,
    Say(String),
}

#[derive(Clone, PartialEq, Eq, Debug)]
enum At {
    Pending(usize),
    Running(usize),
    /// Signalled; its end writes nothing.
    Stopping,
    Ended(Ended),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Run {
    plan: Plan,
    at: [At; 2],
    fold: [Ended; 2],
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Gating {
    Going(Run),
    Stopping(Signal, Run),
    Done(Done),
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Done {
    Ran([Ended; 2]),
    Stopped(Signal),
}

fn ix(half: Half) -> usize {
    match half {
        Half::Tree => 0,
        Half::Live => 1,
    }
}

fn other(half: Half) -> Half {
    match half {
        Half::Tree => Half::Live,
        Half::Live => Half::Tree,
    }
}

/// Red over silent over green.
fn worse(a: Ended, b: Ended) -> Ended {
    let rank = |e: Ended| match e {
        Ended::Judged(Outcome::Green) => 0,
        Ended::Unjudged => 1,
        Ended::Judged(Outcome::Red) => 2,
    };
    if rank(b) > rank(a) { b } else { a }
}

const GREEN: Ended = Ended::Judged(Outcome::Green);

impl Gating {
    /// A run of `plan`, and the effects that start it.
    #[must_use]
    pub fn start(plan: Plan) -> (Gating, Vec<Effect>) {
        let at = |half| {
            if plan.steps(half).is_empty() {
                At::Ended(Ended::Unjudged)
            } else {
                At::Pending(0)
            }
        };
        let run = Run {
            at: [at(Half::Tree), at(Half::Live)],
            plan,
            fold: [GREEN; 2],
        };
        settle(Gating::Going(run), Vec::new())
    }
}

/// The machine's one transition.
#[must_use]
pub fn step(gating: Gating, msg: Msg) -> (Gating, Vec<Effect>) {
    let mut fx = Vec::new();
    let gating = match (gating, msg) {
        (done @ Gating::Done(_), _) => return (done, fx),
        (Gating::Going(mut run), Msg::Stop(signal)) => {
            run.stop_all(&mut fx);
            Gating::Stopping(signal, run)
        }
        (stopping @ Gating::Stopping(..), Msg::Stop(_)) => stopping,
        (Gating::Going(mut run), msg) => {
            run.take(msg, &mut fx);
            Gating::Going(run)
        }
        (Gating::Stopping(signal, mut run), msg) => {
            run.take(msg, &mut fx);
            Gating::Stopping(signal, run)
        }
    };
    settle(gating, fx)
}

/// Starts what may start, and ends the run once both halves have ended.
fn settle(gating: Gating, mut fx: Vec<Effect>) -> (Gating, Vec<Effect>) {
    let gating = match gating {
        Gating::Going(mut run) => {
            run.advance(&mut fx);
            match run.ended() {
                Some(ended) => Gating::Done(Done::Ran(ended)),
                None => Gating::Going(run),
            }
        }
        Gating::Stopping(signal, run) => match run.ended() {
            Some(_) => Gating::Done(Done::Stopped(signal)),
            None => Gating::Stopping(signal, run),
        },
        done @ Gating::Done(_) => done,
    };
    (gating, fx)
}

impl Run {
    fn at(&mut self, half: Half) -> &mut At {
        &mut self.at[ix(half)]
    }

    fn ended(&self) -> Option<[Ended; 2]> {
        match &self.at {
            [At::Ended(tree), At::Ended(live)] => Some([*tree, *live]),
            _ => None,
        }
    }

    fn take(&mut self, msg: Msg, fx: &mut Vec<Effect>) {
        match msg {
            Msg::Stop(_) => {}
            Msg::Grace => {
                for half in Half::BOTH {
                    if let At::Stopping = self.at(half) {
                        fx.push(Effect::SignalGroup(half, Signal::KILL));
                    }
                }
            }
            Msg::Ended(half, ended) => match self.at(half).clone() {
                At::Running(at) => self.finish(half, at, ended, fx),
                At::Stopping => {
                    fx.push(Effect::RemoveWorktree);
                    self.end(half, Ended::Unjudged, fx);
                }
                At::Pending(_) | At::Ended(_) => {}
            },
        }
    }

    fn finish(&mut self, half: Half, at: usize, ended: Ended, fx: &mut Vec<Effect>) {
        fx.push(Effect::RemoveWorktree);
        let fold = worse(self.fold[ix(half)], ended);
        self.fold[ix(half)] = fold;
        match (ended, self.plan.on_red) {
            (GREEN, _) | (_, OnRed::GoOn) => *self.at(half) = At::Pending(at + 1),
            (_, OnRed::Stop) => self.end(half, ended, fx),
        }
    }

    /// The half ends: its row.
    fn end(&mut self, half: Half, ended: Ended, fx: &mut Vec<Effect>) {
        *self.at(half) = At::Ended(ended);
        if let Ended::Judged(outcome) = ended {
            fx.push(Effect::Write(half, outcome));
        }
    }

    /// Every group still running signalled in this one step, before anything that waits (one a
    /// red already stopped, again); then the halves with no child end.
    fn stop_all(&mut self, fx: &mut Vec<Effect>) {
        let mut signalled = false;
        for half in Half::BOTH {
            if let At::Running(_) | At::Stopping = self.at(half) {
                fx.push(Effect::SignalGroup(half, Signal::TERM));
                *self.at(half) = At::Stopping;
                signalled = true;
            }
        }
        if signalled {
            fx.push(Effect::WakeGrace);
        }
        for half in Half::BOTH {
            if let At::Pending(_) = self.at(half) {
                self.end(half, Ended::Unjudged, fx);
            }
        }
    }

    /// Starts each half's next step whose wait is met, until none can.
    fn advance(&mut self, fx: &mut Vec<Effect>) {
        let mut moved = true;
        while moved {
            moved = false;
            for half in Half::BOTH {
                let At::Pending(at) = *self.at(half) else {
                    continue;
                };
                match self.plan.steps(half).get(at).cloned() {
                    None => self.end(half, self.fold[ix(half)], fx),
                    Some(step) if self.passed(other(half), step.after) => {
                        fx.push(Effect::Start(half, step.steps));
                        *self.at(half) = At::Running(at);
                    }
                    Some(_) => continue,
                }
                moved = true;
            }
        }
    }

    /// Whether `half` has ended its step `after`.
    fn passed(&self, half: Half, after: Option<usize>) -> bool {
        after.is_none_or(|step| match &self.at[ix(half)] {
            At::Pending(at) | At::Running(at) => *at > step,
            At::Stopping => false,
            At::Ended(_) => true,
        })
    }
}
