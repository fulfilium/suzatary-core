//! The laws a world is held to beyond its schema's, checked over runs of the host's own code: from
//! no cursor twice and from its own cursor once, all at one instant over one tape, then the runs
//! the tape scripts.

use std::fmt;
use std::sync::Arc;

use suzatary_services::plugin::admit;

use crate::step::{Expect, Step};
use crate::{Hosted, Pulled, Run, Synced, Tape};

/// One law of a trial, in the order they are checked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Law {
    /// The run answers, and every request it makes is answered.
    Replays,
    /// Every item parses into the schema, prints back the same, and says the plugin wrote it; every
    /// message is bytes the host received and names a leaf its account declares.
    Items,
    /// A second run from no cursor gives the same items, cursor and requests.
    Deterministic,
    /// A run from its own cursor answers and emits no item the first run did not, so learning
    /// it after the first learns nothing.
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
    /// The place of the first item of `self` that `first` lacks.
    fn novel(&self, first: &Self) -> Option<usize>;
}

impl Answer for Synced {
    fn count(&self) -> usize {
        self.items.len()
    }

    fn cursor(&self) -> &[u8] {
        &self.cursor
    }

    fn novel(&self, first: &Self) -> Option<usize> {
        self.items
            .iter()
            .position(|item| !first.items.contains(item))
            .map(|place| place + 1)
    }
}

/// Three runs of one world with one set of effects.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trial<T> {
    first: Run<T>,
    again: Run<T>,
    onward: Run<T>,
}

impl<T: Answer> Trial<T> {
    /// Run twice from no cursor, then from the first run's cursor.
    #[must_use]
    pub fn of(run: impl Fn(Option<&[u8]>) -> Run<T>) -> Self {
        let first = run(None);
        let again = run(None);
        let cursor = first.result.as_ref().ok().map(|answer| answer.cursor());
        let onward = run(cursor);
        Self {
            first,
            again,
            onward,
        }
    }

    /// Hold the trial to every law but the scripted steps, in order: the first run's answer, or
    /// the first law broken. `admit` is the world's own reading of one answer, for `Items`.
    ///
    /// # Errors
    /// The first [`Broken`] law.
    pub fn laws(&self, admit: impl Fn(&T) -> Result<(), String>) -> Result<&T, Broken> {
        let broken = |law, why: String| Broken { law, why };
        let first = answered(&self.first).map_err(|why| broken(Law::Replays, why))?;
        admit(first).map_err(|why| broken(Law::Items, why))?;
        if (&self.again.result, &self.again.fetches) != (&self.first.result, &self.first.fetches) {
            return Err(broken(
                Law::Deterministic,
                "a second run from no cursor gave other items, another cursor or other requests"
                    .to_owned(),
            ));
        }
        let onward = answered(&self.onward)
            .map_err(|why| broken(Law::Idempotent, format!("from its own cursor, {why}")))?;
        match onward.novel(first) {
            Some(place) => Err(broken(
                Law::Idempotent,
                format!("from its own cursor, item {place} is one the first run did not emit"),
            )),
            None => Ok(first),
        }
    }
}

/// What `run` answered, when it answered and every request it made was answered.
fn answered<T>(run: &Run<T>) -> Result<&T, String> {
    let synced = run
        .result
        .as_ref()
        .map_err(|failed| format!("the run failed: {failed}"))?;
    match run
        .fetches
        .iter()
        .find_map(|fetch| fetch.outcome.as_ref().err())
    {
        Some(refused) => Err(format!(
            "a request was refused ({refused}); in a trial every request is answered from the tape"
        )),
        None => Ok(synced),
    }
}

/// Run each of `steps` from the cursor the one before left, from none for the first, and hold it
/// to what the tape expects of it.
fn follow<T: Answer>(
    steps: &[Step],
    run: impl Fn(Option<&Step>, Option<&[u8]>) -> Run<T>,
    admit: impl Fn(&T) -> Result<(), String>,
) -> Result<(), Broken> {
    let mut cursor: Option<Vec<u8>> = None;
    for (place, step) in steps.iter().enumerate() {
        let broken = |why: String| Broken {
            law: Law::Steps,
            why: format!("step {}: {why}", place + 1),
        };
        let ran = run(Some(step), cursor.as_deref());
        match &step.expect {
            Expect::Items(count) => {
                let answer = answered(&ran).map_err(broken)?;
                admit(answer).map_err(broken)?;
                if answer.count() != *count {
                    return Err(broken(format!(
                        "it answered {}, not {count}",
                        answer.count()
                    )));
                }
                cursor = Some(answer.cursor().to_vec());
            }
            Expect::Fails(words) => match &ran.result {
                Ok(_) => {
                    return Err(broken(format!(
                        "it answered, and should fail with {words:?}"
                    )));
                }
                Err(failed) if failed.to_string().contains(words.as_str()) => {}
                Err(failed) => {
                    return Err(broken(format!("it failed with {failed}, not {words:?}")));
                }
            },
        }
    }
    Ok(())
}

/// What a tape's trial of a bundle held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Held {
    /// How many items, or messages, the first run answered.
    pub items: usize,
    /// How many runs the tape scripts.
    pub steps: usize,
}

impl Held {
    /// The laws this tape put to the bundle: `Steps` only when the tape scripts a run.
    pub fn laws(self) -> impl Iterator<Item = Law> {
        Law::ALL
            .into_iter()
            .filter(move |law| *law != Law::Steps || self.steps > 0)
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
}

/// Hold `hosted`, in the world it exports, to every law over `tape`.
///
/// # Errors
/// The first law broken, or a tape of the other world.
pub fn hold(hosted: &Hosted, tape: &Arc<Tape>) -> Result<Held, Unheld> {
    let effects = tape.effects();
    let steps = tape.steps();
    match (hosted, tape.mailbox()) {
        (Hosted::Source(source), None) => {
            let sync = |cursor: Option<&[u8]>| source.sync(&effects, cursor);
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
            let first = Trial::of(sync).laws(admits)?.count();
            follow(steps, |_, cursor| sync(cursor), admits)?;
            Ok(Held {
                items: first,
                steps: steps.len(),
            })
        }
        (Hosted::Mailbox(mail), Some(account)) => {
            let landing = account.landing();
            let pull = |step: Option<&Step>, cursor: Option<&[u8]>| {
                let ask = step.and_then(|step| step.ask.as_ref());
                let opens = Arc::clone(account) as Arc<_>;
                mail.pull(&effects, opens, ask.unwrap_or(account.ask()), cursor)
            };
            let admits = |pulled: &Pulled| {
                pulled
                    .clone()
                    .admit(&landing)
                    .map(|_| ())
                    .map_err(|refused| refused.to_string())
            };
            let first = Trial::of(|cursor| pull(None, cursor)).laws(admits)?.count();
            follow(steps, pull, admits)?;
            Ok(Held {
                items: first,
                steps: steps.len(),
            })
        }
        (Hosted::Source(_), Some(_)) => Err(Unheld::NotAMailbox),
        (Hosted::Mailbox(_), None) => Err(Unheld::NoMailbox),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use super::*;
    use crate::RunError;

    fn step(expect: Expect) -> Step {
        Step { ask: None, expect }
    }

    fn answer(cursor: &str) -> Run<Synced> {
        Run {
            result: Ok(Synced {
                items: vec![b"item".to_vec()],
                cursor: cursor.as_bytes().to_vec(),
            }),
            fetches: Vec::new(),
            said: Vec::new(),
        }
    }

    /// Each step starts from the cursor the one before left, a failed step leaves it where it
    /// was, and a step is held to the outcome the tape declares, not to success.
    #[test]
    fn steps_follow_one_cursor_and_hold_each_outcome_the_tape_declares() {
        let steps = [
            step(Expect::Items(1)),
            step(Expect::Fails("time budget".to_owned())),
            step(Expect::Items(1)),
        ];
        let starts = RefCell::new(Vec::new());
        let run = |step: Option<&Step>, cursor: Option<&[u8]>| {
            starts.borrow_mut().push(cursor.map(<[u8]>::to_vec));
            match step.map(|step| &step.expect) {
                Some(Expect::Fails(_)) => Run {
                    result: Err(RunError::Deadline),
                    fetches: Vec::new(),
                    said: Vec::new(),
                },
                _ => answer("later"),
            }
        };
        assert_eq!(follow(&steps, run, |_| Ok(())), Ok(()));
        assert_eq!(
            *starts.borrow(),
            [None, Some(b"later".to_vec()), Some(b"later".to_vec())]
        );
        for (expect, said) in [
            (Expect::Items(2), "it answered 1, not 2"),
            (
                Expect::Fails("words".to_owned()),
                "it answered, and should fail",
            ),
        ] {
            let broken = follow(&[step(expect)], |_, _| answer("later"), |_| Ok(()));
            let broken = broken.expect_err("a step that does not do what it says");
            assert_eq!(broken.law, Law::Steps);
            assert!(broken.why.contains(said), "{}", broken.why);
        }
        let other = Run {
            result: Err(RunError::Memory),
            ..answer("")
        };
        let words = step(Expect::Fails("time budget".to_owned()));
        let broken = follow(&[words], |_, _| other.clone(), |_| Ok(())).expect_err("other words");
        assert!(broken.why.contains("not \"time budget\""), "{}", broken.why);
    }
}
