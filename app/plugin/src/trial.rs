//! The laws a world is held to beyond its schema's, checked over runs of the host's own code: from
//! no cursor twice and from its own cursor once, all at one instant over one tape, then the runs
//! the tape scripts, each in the world the tape has made by then.

use std::fmt;
use std::sync::Arc;

use suzatary_health::health::plugin::Refusal;
use suzatary_services::plugin::admit;

use crate::looking::{Expected, Looking};
use crate::sinking::{Outcome, Sinking};
use crate::step::{Expect, Fixpoint, Opening, Step};
use crate::tape::Check;
use crate::{Hits, Hosted, Lookup, Pulled, Run, Sink, Synced, Tape, Unperformed};

/// One law of a trial, in the order they are checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Law {
    /// The run answers, and every request it makes is on the tape; a sink's requests are performed
    /// against the tape. A request the tape answers as lost is on it: the plugin sees the loss.
    Replays,
    /// Every item parses into the schema, prints back the same, and says the plugin wrote it; every
    /// message is bytes the host received and names a leaf its account declares; every request of
    /// a sink is one the manifest allows, and the tape's own. A first run that fails has none.
    Items,
    /// A second run from no cursor gives the same items, cursor and requests; a first run that
    /// fails gives the same failure. A second render of a sink's object gives the same requests.
    Deterministic,
    /// A run from its own cursor answers and emits no item the runs before it did not, so learning
    /// it after them learns nothing. The tape says which runs those are: the first, or all it
    /// scripts ([`Fixpoint`]). A first run that fails has no cursor, and this law has nothing to
    /// ask of it.
    Idempotent,
    /// Each run the tape scripts does what the tape says.
    Steps,
}

impl Law {
    /// Every law, in the order a trial checks them.
    pub const ALL: [Law; 5] = [
        Law::Replays,
        Law::Items,
        Law::Deterministic,
        Law::Idempotent,
        Law::Steps,
    ];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Law::Replays => "replays",
            Law::Items => "items",
            Law::Deterministic => "deterministic",
            Law::Idempotent => "idempotent",
            Law::Steps => "steps",
        }
    }
}

impl fmt::Display for Law {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The first law a trial broke, and why, in the host's words.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("it breaks the law `{law}`: {why}")]
pub struct Broken {
    pub law: Law,
    pub why: String,
}

/// What a world answers, as the laws read it.
pub trait Answer: Clone + Eq {
    /// How many items, or messages.
    fn count(&self) -> usize;
    /// What the next call starts from.
    fn cursor(&self) -> &[u8];
    /// The place of the first item of `self` that none of the `earlier` answers holds.
    fn novel(&self, earlier: &[&Self]) -> Option<usize>;
}

impl Answer for Synced {
    fn count(&self) -> usize {
        self.items.len()
    }

    fn cursor(&self) -> &[u8] {
        &self.cursor
    }

    fn novel(&self, earlier: &[&Self]) -> Option<usize> {
        self.items
            .iter()
            .position(|item| earlier.iter().all(|run| !run.items.contains(item)))
            .map(|place| place + 1)
    }
}

/// The runs of a tape's first run: twice from no cursor, and once from its own cursor when the
/// tape claims a fixpoint there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trial<T> {
    first: Run<T>,
    again: Run<T>,
    onward: Option<Run<T>>,
}

impl<T: Answer> Trial<T> {
    /// Run twice from no cursor, then, when `opening` puts the fixpoint after the first run, from
    /// the first run's cursor.
    #[must_use]
    pub fn of(opening: &Opening, run: impl Fn(Option<&[u8]>) -> Run<T>) -> Self {
        let first = run(None);
        let again = run(None);
        let onward = match opening {
            Opening::Answers(Fixpoint::First) => {
                Some(run(first.result.as_ref().ok().map(Answer::cursor)))
            }
            Opening::Answers(Fixpoint::Last) | Opening::Fails(_) => None,
        };
        Self {
            first,
            again,
            onward,
        }
    }

    /// Hold the trial to every law but the scripted steps and a fixpoint after them, in order: the
    /// first run's answer, none when the tape says it fails, or the first law broken. `admit` is
    /// the world's own reading of one answer, for `Items`.
    ///
    /// # Errors
    /// The first [`Broken`] law.
    pub fn laws(
        &self,
        opening: &Opening,
        admit: impl Fn(&T) -> Result<(), String>,
    ) -> Result<Option<&T>, Broken> {
        let broken = |law, why: String| Broken { law, why };
        let first = match opening {
            Opening::Fails(words) => {
                failed(&self.first, words).map_err(|why| broken(Law::Replays, why))?;
                None
            }
            Opening::Answers(_) => {
                let first = answered(&self.first).map_err(|why| broken(Law::Replays, why))?;
                admit(first).map_err(|why| broken(Law::Items, why))?;
                Some(first)
            }
        };
        if (&self.again.result, &self.again.fetches) != (&self.first.result, &self.first.fetches) {
            return Err(broken(
                Law::Deterministic,
                "a second run from no cursor gave other items, another cursor or other requests"
                    .to_owned(),
            ));
        }
        if let (Some(first), Some(onward)) = (first, &self.onward) {
            let onward = answered(onward)
                .map_err(|why| broken(Law::Idempotent, format!("from its own cursor, {why}")))?;
            if let Some(place) = onward.novel(&[first]) {
                return Err(broken(
                    Law::Idempotent,
                    format!("from its own cursor, item {place} is one the first run did not emit"),
                ));
            }
        }
        Ok(first)
    }
}

/// What `run` answered, when it answered and every request it made is on the tape.
fn answered<T>(run: &Run<T>) -> Result<&T, String> {
    let synced = run
        .result
        .as_ref()
        .map_err(|failed| format!("the run failed: {failed}"))?;
    off_the_tape(
        run.fetches
            .iter()
            .filter_map(|fetch| fetch.outcome.as_ref().err()),
    )?;
    Ok(synced)
}

/// Fails with the first of `refusals` that is not a word of the tape: a request the tape does not
/// hold is refused as unreachable, and one it states as lost is the tape's own answer.
fn off_the_tape<'a>(mut refusals: impl Iterator<Item = &'a Refusal>) -> Result<(), String> {
    match refusals.find(|refused| !on_the_tape(refused)) {
        Some(refused) => Err(format!(
            "a request was refused ({refused}); in a trial every request is on the tape"
        )),
        None => Ok(()),
    }
}

/// Whether the tape itself says `refused`.
const fn on_the_tape(refused: &Refusal) -> bool {
    match refused {
        Refusal::Lost => true,
        Refusal::BadUrl(_)
        | Refusal::OriginNotAllowed(_)
        | Refusal::PathNotAllowed(_)
        | Refusal::HeaderNotDeclared(_)
        | Refusal::HeaderTwice(_)
        | Refusal::BadHeaderValue(_)
        | Refusal::GrantNotDeclared(_)
        | Refusal::GrantNotForReading(_)
        | Refusal::GrantNotForSending(_)
        | Refusal::GrantNotReaching(_)
        | Refusal::GrantNoBearer(_)
        | Refusal::SignInFailed { .. }
        | Refusal::NeedsAdministrator { .. }
        | Refusal::GrantLacksParts { .. }
        | Refusal::CredentialNotDeclared(_)
        | Refusal::CredentialUnset(_)
        | Refusal::CredentialUnavailable(_)
        | Refusal::CredentialNotAUrl(_)
        | Refusal::InTheClear(_)
        | Refusal::Echoed(_)
        | Refusal::TooManyFetches
        | Refusal::TooManyRequests
        | Refusal::BodyTooLarge
        | Refusal::Unreachable
        | Refusal::TimedOut => false,
    }
}

/// Whether `run` failed, and its error says `words`.
fn failed<T>(run: &Run<T>, words: &str) -> Result<(), String> {
    match &run.result {
        Ok(_) => Err(format!("it answered, and should fail with {words:?}")),
        Err(failure) if failure.to_string().contains(words) => Ok(()),
        Err(failure) => Err(format!("it failed with {failure}, not {words:?}")),
    }
}

/// What the runs of a script answered, and where the last of them left the cursor.
struct Script<T> {
    answers: Vec<T>,
    cursor: Option<Vec<u8>>,
}

/// `ran` held to what `expect` says of it: the answer it gave, or none when it was to fail.
fn meets<'r, T: Answer>(
    expect: &Expect,
    ran: &'r Run<T>,
    admit: impl Fn(&T) -> Result<(), String>,
) -> Result<Option<&'r T>, String> {
    let answer = || {
        let answer = answered(ran)?;
        admit(answer)?;
        Ok::<_, String>(answer)
    };
    match expect {
        Expect::Fails(words) => failed(ran, words).map(|()| None),
        Expect::Answers => answer().map(Some),
        Expect::Items(items) => {
            let answer = answer()?;
            match answer.count() {
                count if count == *items => Ok(Some(answer)),
                count => Err(format!("it answered {count}, not {items}")),
            }
        }
        Expect::Window(window) => {
            let answer = answer()?;
            match answer.count() {
                count if count <= window.get() => Ok(Some(answer)),
                count => Err(format!("it answered {count}, past a window of {window}")),
            }
        }
    }
}

/// Run each of `steps` from the cursor the one before left, from none for the first, and hold it
/// to what the tape expects of it. A step that fails leaves the cursor where it was.
fn follow<T: Answer>(
    steps: &[Step],
    run: impl Fn(Option<&Step>, Option<&[u8]>) -> Run<T>,
    admit: impl Fn(&T) -> Result<(), String>,
) -> Result<Script<T>, Broken> {
    let mut script = Script {
        answers: Vec::new(),
        cursor: None,
    };
    for (place, step) in steps.iter().enumerate() {
        let broken = |why: String| Broken {
            law: Law::Steps,
            why: format!("step {}: {why}", place + 1),
        };
        let ran = run(Some(step), script.cursor.as_deref());
        if let Some(answer) = meets(&step.expect, &ran, &admit).map_err(broken)? {
            script.cursor = Some(answer.cursor().to_vec());
            script.answers.push(answer.clone());
        }
    }
    Ok(script)
}

/// The fixpoint a tape claims after its last run: `onward`, a run from the cursor that run left,
/// emits nothing the first run or any step did not.
fn settle<T: Answer>(first: &T, script: &Script<T>, onward: &Run<T>) -> Result<(), Broken> {
    let broken = |why: String| Broken {
        law: Law::Idempotent,
        why: format!("from the cursor of the last run, {why}"),
    };
    let onward = answered(onward).map_err(broken)?;
    let earlier: Vec<&T> = std::iter::once(first).chain(&script.answers).collect();
    match onward.novel(&earlier) {
        Some(place) => Err(broken(format!(
            "item {place} is one no earlier run emitted"
        ))),
        None => Ok(()),
    }
}

/// The laws over one world's runs: the trial of its first run, then the steps, then the fixpoint
/// the tape claims after them.
fn over<T: Answer>(
    tape: &Tape,
    run: impl Fn(Option<&Step>, Option<&[u8]>) -> Run<T>,
    admit: impl Fn(&T) -> Result<(), String>,
) -> Result<Held, Broken> {
    let opening = tape.opening();
    let steps = tape.steps();
    let trial = Trial::of(opening, |cursor| run(None, cursor));
    let first = trial.laws(opening, &admit)?;
    let script = follow(steps, &run, &admit)?;
    if let (Opening::Answers(Fixpoint::Last), Some(first)) = (opening, first) {
        let from = script.cursor.as_deref().unwrap_or_else(|| first.cursor());
        settle(first, &script, &run(steps.last(), Some(from)))?;
    }
    Ok(Held {
        opened: first.map_or(Opened::Failed, |first| Opened::Answered(first.count())),
        steps: steps.len(),
    })
}

/// How a tape's first run ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Opened {
    /// It answered this many items, or messages.
    Answered(usize),
    /// A sink rendered this many requests.
    Rendered(usize),
    /// It failed, as the tape says.
    Failed,
}

/// What a tape's trial of a bundle held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Held {
    pub opened: Opened,
    /// How many runs the tape scripts.
    pub steps: usize,
}

impl Held {
    /// How many items, or messages, the first run answered; none when it failed.
    #[must_use]
    pub fn items(self) -> usize {
        match self.opened {
            Opened::Answered(items) | Opened::Rendered(items) => items,
            Opened::Failed => 0,
        }
    }

    /// The laws this tape put to the bundle: `Steps` only when the tape scripts a run, and not
    /// `Items` or `Idempotent` of a first run that fails, which answers nothing to hold to them.
    pub fn laws(self) -> impl Iterator<Item = Law> {
        Law::ALL.into_iter().filter(move |law| match law {
            Law::Replays | Law::Deterministic => true,
            Law::Items => self.opened != Opened::Failed,
            Law::Idempotent => matches!(self.opened, Opened::Answered(_)),
            Law::Steps => self.steps > 0,
        })
    }
}

/// Why a bundle was not held to a tape.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Unheld {
    /// A law the bundle breaks.
    #[error("{0}")]
    Broken(#[from] Broken),
    /// A source that the tape gives a mailbox.
    #[error("the bundle is a source, and the tape declares a mailbox")]
    NotAMailbox,
    /// A mailbox that the tape gives no `[mailbox]`.
    #[error("the bundle is a mailbox, and the tape declares none")]
    NoMailbox,
    /// A source or a mailbox that the tape gives a sink's object.
    #[error("the bundle is not a sink, and the tape declares a sink")]
    NotASink,
    /// A sink that the tape gives no `[sink]`.
    #[error("the bundle is a sink, and the tape declares none")]
    NoSink,
    /// A source, a mailbox or a sink that the tape gives a lookup's query.
    #[error("the bundle is not a lookup, and the tape declares a lookup")]
    NotALookup,
    /// A lookup that the tape gives no `[lookup]`.
    #[error("the bundle is a lookup, and the tape declares none")]
    NoLookup,
}

/// Hold `hosted`, in the world it exports, to every law over `tape`.
///
/// # Errors
/// The first law broken, or a tape of the other world.
pub fn hold(hosted: &Hosted, tape: &Tape) -> Result<Held, Unheld> {
    let world = |step: Option<&Step>| {
        step.map_or_else(|| Arc::clone(tape.world()), |step| Arc::clone(&step.world))
    };
    match (hosted, tape.world().mailbox(), tape.trial()) {
        (Hosted::Source(source), None, Check::Runs) => {
            let sync = |step: Option<&Step>, cursor: Option<&[u8]>| {
                source.sync(&world(step).effects(), cursor)
            };
            let admits = |synced: &Synced| {
                synced
                    .items
                    .iter()
                    .enumerate()
                    .try_for_each(|(place, item)| {
                        admit(source.schema(), source.allowed().name(), item)
                            .map(|_| ())
                            .map_err(|refused| format!("item {}: {refused}", place + 1))
                    })
            };
            Ok(over(tape, sync, admits)?)
        }
        (Hosted::Mailbox(mail), Some(account), Check::Runs) => {
            let landing = account.landing();
            let pull = |step: Option<&Step>, cursor: Option<&[u8]>| {
                let world = world(step);
                // A step's world has a mailbox exactly when the tape's does.
                let held = world.mailbox().unwrap_or(account);
                let ask = step.and_then(|step| step.ask.as_ref());
                mail.pull(
                    &world.effects(),
                    Arc::clone(held) as Arc<_>,
                    ask.unwrap_or(held.ask()),
                    cursor,
                )
            };
            let admits = |pulled: &Pulled| {
                pulled
                    .clone()
                    .admit(&landing)
                    .map(|_| ())
                    .map_err(|refused| refused.to_string())
            };
            Ok(over(tape, pull, admits)?)
        }
        (Hosted::Sink(sink), _, Check::Sink(sinking)) => Ok(sunk(sink, tape, sinking)?),
        (Hosted::Lookup(lookup), _, Check::Lookup(looking)) => Ok(looked(lookup, tape, looking)?),
        (Hosted::Source(_), Some(_), Check::Runs) => Err(Unheld::NotAMailbox),
        (Hosted::Mailbox(_), None, Check::Runs) => Err(Unheld::NoMailbox),
        (Hosted::Sink(_), _, Check::Runs | Check::Lookup(_)) => Err(Unheld::NoSink),
        (Hosted::Lookup(_), _, Check::Runs | Check::Sink(_)) => Err(Unheld::NoLookup),
        (Hosted::Source(_) | Hosted::Mailbox(_), _, Check::Sink(_)) => Err(Unheld::NotASink),
        (Hosted::Source(_) | Hosted::Mailbox(_), _, Check::Lookup(_)) => Err(Unheld::NotALookup),
    }
}

/// The laws over a sink's one object: it renders, every request is the manifest's and the tape's,
/// each is performed against the tape's answers, and a second render gives the same requests.
fn sunk(sink: &Sink, tape: &Tape, sinking: &Sinking) -> Result<Held, Broken> {
    let broken = |law, why: String| Broken { law, why };
    let effects = tape.world().effects();
    let object = sinking.object();
    let first = sink.render(&effects, object);
    let again = sink.render(&effects, object);
    let prepared = sink.admit(object, first.result.clone());
    let opened = match (sinking.outcome(), prepared) {
        (Outcome::Refuses(words), Err(refusal)) => {
            if !refusal.to_string().contains(words) {
                let why = format!("it refused with {refusal}, not {words:?}");
                return Err(broken(Law::Replays, why));
            }
            Opened::Failed
        }
        (Outcome::Refuses(words), Ok(_)) => {
            let why = format!("it admitted the object, and should refuse with {words:?}");
            return Err(broken(Law::Replays, why));
        }
        (Outcome::Sends(_), Err(Unperformed::Render(failed))) => {
            return Err(broken(Law::Replays, format!("the run failed: {failed}")));
        }
        (Outcome::Sends(_), Err(refused @ Unperformed::Refused { .. })) => {
            return Err(broken(Law::Items, refused.to_string()));
        }
        (Outcome::Sends(expected), Ok(prepared)) => {
            let sent = prepared.requests();
            if sent.len() != expected.len() {
                let why = format!(
                    "it rendered {} requests, not {}",
                    sent.len(),
                    expected.len()
                );
                return Err(broken(Law::Items, why));
            }
            for (place, (request, wanted)) in sent.iter().zip(expected).enumerate() {
                if let Some(why) = wanted.differs(request) {
                    return Err(broken(Law::Items, format!("request {}: {why}", place + 1)));
                }
            }
            let count = sent.len();
            let answers = prepared
                .send(&effects)
                .unwrap_or_else(|refused| vec![Err(refused)]);
            off_the_tape(answers.iter().filter_map(|answer| answer.as_ref().err()))
                .map_err(|why| broken(Law::Replays, why))?;
            Opened::Rendered(count)
        }
    };
    if (&again.result, &again.fetches) != (&first.result, &first.fetches) {
        return Err(broken(
            Law::Deterministic,
            "a second render of the object gave other requests".to_owned(),
        ));
    }
    Ok(Held { opened, steps: 0 })
}

/// The laws over a lookup's one query: it answers what the tape says, every fetch is admitted and
/// answered by the tape, and a second ask gives the same answer through the same fetches.
fn looked(lookup: &Lookup, tape: &Tape, looking: &Looking) -> Result<Held, Broken> {
    let broken = |law, why: String| Broken { law, why };
    let effects = tape.world().effects();
    let first = lookup.run(&effects, looking.query());
    let again = lookup.run(&effects, looking.query());
    let refusals = first
        .fetches
        .iter()
        .filter_map(|fetch| fetch.outcome.as_ref().err());
    off_the_tape(refusals).map_err(|why| broken(Law::Replays, why))?;
    let opened = match (looking.outcome(), &first.result) {
        (Expected::Refuses(words), Err(failed)) => {
            if !failed.to_string().contains(words) {
                let why = format!("it failed with {failed}, not {words:?}");
                return Err(broken(Law::Replays, why));
            }
            Opened::Failed
        }
        (Expected::Refuses(words), Ok(_)) => {
            let why = format!("it answered, and should fail with {words:?}");
            return Err(broken(Law::Replays, why));
        }
        (Expected::Items(_), Err(failed)) => {
            return Err(broken(Law::Replays, format!("the run failed: {failed}")));
        }
        (Expected::Items(expected), Ok(hits)) => {
            let admitted = Hits::admit(hits.clone())
                .map_err(|refused| broken(Law::Items, refused.to_string()))?;
            if admitted.as_slice() != expected.as_slice() {
                let why = format!(
                    "it answered {} hits, and they are not the tape's {}",
                    hits.len(),
                    expected.len()
                );
                return Err(broken(Law::Items, why));
            }
            Opened::Answered(hits.len())
        }
    };
    if first.fetches.len() != looking.fetches() {
        let why = format!(
            "it made {} fetches, not {}",
            first.fetches.len(),
            looking.fetches()
        );
        return Err(broken(Law::Items, why));
    }
    if (&again.result, &again.fetches) != (&first.result, &first.fetches) {
        return Err(broken(
            Law::Deterministic,
            "a second ask of the query gave another answer".to_owned(),
        ));
    }
    Ok(Held { opened, steps: 0 })
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::BTreeMap;
    use std::num::NonZeroUsize;
    use std::sync::Arc;
    use std::time::Duration;

    use super::*;
    use crate::{RunError, World};

    fn step(expect: Expect) -> Step {
        let world = World {
            at: Duration::ZERO,
            credentials: Arc::default(),
            answers: BTreeMap::new(),
            mailbox: None,
        };
        Step {
            ask: None,
            expect,
            world: Arc::new(world),
        }
    }

    fn answering(items: &[&str], cursor: &str) -> Run<Synced> {
        Run {
            result: Ok(Synced {
                items: items.iter().map(|item| item.as_bytes().to_vec()).collect(),
                cursor: cursor.as_bytes().to_vec(),
            }),
            fetches: Vec::new(),
            said: Vec::new(),
        }
    }

    fn answer(cursor: &str) -> Run<Synced> {
        answering(&["item"], cursor)
    }

    fn failing(failure: RunError) -> Run<Synced> {
        Run {
            result: Err(failure),
            ..answer("")
        }
    }

    /// The tape states a lost answer, so a plugin that skips it replays; a request the tape does
    /// not hold is refused as unreachable, and that breaks the law.
    #[test]
    fn a_lost_answer_is_on_the_tape_and_a_missing_request_is_not() {
        let fetching = |outcome| Run {
            fetches: vec![crate::run::Fetch {
                credential: None,
                outcome: Err(outcome),
            }],
            ..answer("")
        };
        assert!(answered(&fetching(Refusal::Lost)).is_ok());
        let why = answered(&fetching(Refusal::Unreachable)).expect_err("a request off the tape");
        assert!(why.contains("every request is on the tape"), "{why}");
    }

    /// Each step starts from the cursor the one before left, a failed step leaves it where it
    /// was, and a step is held to the outcome the tape declares, not to success.
    #[test]
    fn steps_follow_one_cursor_and_hold_each_outcome_the_tape_declares() {
        let steps = [
            step(Expect::Items(1)),
            step(Expect::Fails("time budget".to_owned())),
            step(Expect::Window(NonZeroUsize::MIN)),
            step(Expect::Answers),
        ];
        let starts = RefCell::new(Vec::new());
        let run = |step: Option<&Step>, cursor: Option<&[u8]>| {
            starts.borrow_mut().push(cursor.map(<[u8]>::to_vec));
            match step.map(|step| &step.expect) {
                Some(Expect::Fails(_)) => failing(RunError::Deadline),
                _ => answer("later"),
            }
        };
        let script = follow(&steps, run, |_| Ok(())).expect("every step does what it says");
        assert_eq!(script.answers.len(), 3);
        assert_eq!(
            *starts.borrow(),
            [
                None,
                Some(b"later".to_vec()),
                Some(b"later".to_vec()),
                Some(b"later".to_vec())
            ]
        );
        let two = answering(&["a", "b"], "later");
        for (expect, said) in [
            (Expect::Items(1), "it answered 2, not 1"),
            (
                Expect::Window(NonZeroUsize::MIN),
                "it answered 2, past a window of 1",
            ),
            (
                Expect::Fails("words".to_owned()),
                "it answered, and should fail",
            ),
        ] {
            let broken = follow(&[step(expect)], |_, _| two.clone(), |_| Ok(())).err();
            let broken = broken.expect("a step that does not do what it says");
            assert_eq!(broken.law, Law::Steps);
            assert!(broken.why.contains(said), "{}", broken.why);
        }
        let other = failing(RunError::Memory);
        let words = step(Expect::Fails("time budget".to_owned()));
        let broken = follow(&[words], |_, _| other.clone(), |_| Ok(())).err();
        let broken = broken.expect("other words");
        assert!(broken.why.contains("not \"time budget\""), "{}", broken.why);
    }

    /// A tape that says its first run stops part-way asks the fixpoint after its last run, over
    /// what every run of the tape learned; a first run that fails is held to its words and to
    /// being the same twice, and has no fixpoint to ask.
    #[test]
    fn a_fixpoint_is_asked_where_the_tape_claims_it() {
        let learned =
            |items: &[&str], cursor: &str| answering(items, cursor).result.expect("answered");
        let first = learned(&["a"], "page 2");
        let script = Script {
            answers: vec![learned(&["b"], "caught")],
            cursor: Some(b"caught".to_vec()),
        };
        let closes = |onward: Run<Synced>| settle(&first, &script, &onward);
        assert_eq!(closes(answering(&["a", "b"], "caught")), Ok(()));
        let broken = closes(answering(&["c"], "caught")).expect_err("a new item");
        assert_eq!(broken.law, Law::Idempotent);
        let broken = closes(failing(RunError::Deadline)).expect_err("a failed run");
        assert_eq!(broken.law, Law::Idempotent);

        let opens = |opening: &Opening, run: &dyn Fn(Option<&[u8]>) -> Run<Synced>| {
            let trial = Trial::of(opening, run);
            trial
                .laws(opening, |_| Ok(()))
                .map(<Option<&Synced>>::cloned)
        };
        let fails = Opening::Fails("time budget".to_owned());
        let deadline = |_: Option<&[u8]>| failing(RunError::Deadline);
        assert_eq!(opens(&fails, &deadline), Ok(None));
        let other = Opening::Fails("memory".to_owned());
        let broken = opens(&other, &deadline).expect_err("other words");
        assert_eq!(broken.law, Law::Replays);
        let runs = RefCell::new(0);
        let drifting = |_: Option<&[u8]>| {
            *runs.borrow_mut() += 1;
            failing(match *runs.borrow() {
                1 => RunError::Deadline,
                _ => RunError::Memory,
            })
        };
        let twice = Opening::Fails("the plugin".to_owned());
        let broken = opens(&twice, &drifting).expect_err("two failures");
        assert_eq!(broken.law, Law::Deterministic);
        assert_eq!(
            *runs.borrow(),
            2,
            "no run from a cursor a failure never left"
        );
    }
}
