//! What the owner was already asked about the todos of one chain, read from the inbox's cards.

use std::collections::{BTreeMap, BTreeSet};

use super::evidence::{Claim, Evidence, settles};
use super::wording::Worded;
use prodrome_data::event::TodoId;
use suzatary_base::capability::Datetime;
use suzatary_inbox::secretary::inbox::Object;
use suzatary_inbox::secretary::inbox_reading::Reading;
use suzatary_inbox::secretary::proposal::Proposal;

/// One question a card puts. A pair is unordered: which of the two closes is not the question.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Question {
    Mail(TodoId),
    Pair(TodoId, TodoId),
    Over(TodoId),
}

impl Question {
    fn of(todo: &TodoId, evidence: &Evidence) -> Self {
        match evidence {
            Evidence::Mail(_) => Question::Mail(todo.clone()),
            Evidence::Twin(twin) => Question::pair(todo, twin),
            Evidence::Over => Question::Over(todo.clone()),
        }
    }

    fn pair(one: &TodoId, other: &TodoId) -> Self {
        let (least, most) = if one <= other {
            (one, other)
        } else {
            (other, one)
        };
        Question::Pair(least.clone(), most.clone())
    }

    fn todos(&self) -> Vec<&TodoId> {
        match self {
            Question::Mail(todo) | Question::Over(todo) => vec![todo],
            Question::Pair(one, other) => vec![one, other],
        }
    }
}

/// A union over cards, so the order they are read in changes nothing.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Prior {
    /// The todos a card that waits would settle.
    pub settling: BTreeSet<TodoId>,
    /// The todos a card that waits names as the one to keep.
    pub kept: BTreeSet<TodoId>,
    answers: BTreeMap<Question, Datetime>,
}

impl Prior {
    /// The cards about `chain`, whoever asked. An answer holds until its todo, or either todo of
    /// its pair, says something else in its words.
    pub fn of<'a>(
        chain: &str,
        cards: impl Iterator<Item = &'a Object>,
        worded: &BTreeMap<TodoId, Worded>,
    ) -> Self {
        let mut prior = Prior::default();
        for card in cards {
            let Proposal::Changes(changeset) = &card.asked.proposal else {
                continue;
            };
            if changeset.chain() != chain {
                continue;
            }
            for act in changeset.acts().iter().filter(|act| settles(act)) {
                let Ok(todo) = TodoId::new(act.todo()) else {
                    continue;
                };
                let rests = card
                    .asked
                    .reasons
                    .sources()
                    .iter()
                    .filter_map(|source| Evidence::of(chain, &todo, source));
                match &card.reading {
                    Reading::One(answer) if !card.reading.open() => {
                        for evidence in rests {
                            prior.answered(Question::of(&todo, &evidence), answer.at, worded);
                        }
                    }
                    Reading::Standing | Reading::One(_) | Reading::Conflict(_) => {
                        prior.waits(&todo, rests);
                    }
                    Reading::Unreadable(_) => {}
                }
            }
        }
        prior
    }

    /// The card this round just filed for `claim` waits like any other.
    pub fn filed(&mut self, claim: &Claim) {
        self.waits(&claim.todo, claim.rests.as_slice().iter().cloned());
    }

    fn waits(&mut self, todo: &TodoId, rests: impl Iterator<Item = Evidence>) {
        self.settling.insert(todo.clone());
        self.kept
            .extend(rests.filter_map(|evidence| match evidence {
                Evidence::Twin(twin) => Some(twin),
                Evidence::Mail(_) | Evidence::Over => None,
            }));
    }

    fn answered(&mut self, question: Question, at: Datetime, worded: &BTreeMap<TodoId, Worded>) {
        let holds = question
            .todos()
            .into_iter()
            .filter_map(|todo| worded.get(todo)?.said)
            .all(|said| said <= at);
        if holds {
            let latest = self.answers.entry(question).or_insert(at);
            *latest = at.max(*latest);
        }
    }

    /// When the owner last answered a card that closed `todo` on mail: only later mail counts.
    pub fn mail_answered(&self, todo: &TodoId) -> Option<Datetime> {
        self.answers.get(&Question::Mail(todo.clone())).copied()
    }

    pub fn over_answered(&self, todo: &TodoId) -> bool {
        self.answers.contains_key(&Question::Over(todo.clone()))
    }

    /// The todos the owner was asked about beside `todo`, as the same, and answered.
    pub fn apart(&self, todo: &TodoId) -> BTreeSet<TodoId> {
        self.answers
            .keys()
            .filter_map(|question| match question {
                Question::Pair(one, other) if one == todo => Some(other.clone()),
                Question::Pair(one, other) if other == todo => Some(one.clone()),
                Question::Pair(..) | Question::Mail(_) | Question::Over(_) => None,
            })
            .collect()
    }
}
