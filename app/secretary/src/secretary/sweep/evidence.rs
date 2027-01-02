//! What a sweep's card may rest on, and the check that admits one.

use std::collections::BTreeSet;

use super::candidates::{Shown, Subject};
use super::prior::Prior;
use super::{Bounded, Listed};
use prodrome_data::event::TodoId;
use suzatary_base::reference::MailHash;
use suzatary_base::reference::Reference;
use suzatary_base::refusal::{Refusal, shown as quoted};
use suzatary_conversations::nonempty::NonEmpty;
use suzatary_inbox::secretary::changes::Act;
use suzatary_inbox::secretary::proposal::Reasons;
use suzatary_inbox::secretary::revision::Revision;
use suzatary_record::moves::MoveEdit;
use suzatary_record::moves::text::edits;
use suzatary_record::todo::TodoPatch;

/// One thing that shows a todo needs no more work.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Evidence {
    /// A later message says so.
    Mail(MailHash),
    /// This other open todo asks for the same thing.
    Twin(TodoId),
    /// The day the todo itself names is past.
    Over,
}

impl Evidence {
    /// What `source` says about `todo` of `chain`: the todo's own reference is its own words.
    pub fn of(chain: &str, todo: &TodoId, source: &Reference) -> Option<Self> {
        match source {
            Reference::Mail { hash } => Some(Evidence::Mail(hash.clone())),
            Reference::Todo(named) if named.chain.as_str() == chain => Some(if named.id == *todo {
                Evidence::Over
            } else {
                Evidence::Twin(named.id.clone())
            }),
            Reference::Todo(_)
            | Reference::Global(_)
            | Reference::Thread { .. }
            | Reference::Briefing { .. }
            | Reference::Proposal(_)
            | Reference::Batch { .. }
            | Reference::Target(_) => None,
        }
    }
}

/// Whether `act` ends what its todo asks for, or sets the level a situation holds.
pub(crate) fn settles(act: &Act) -> bool {
    match act {
        Act::Complete { .. } | Act::Cancel { .. } | Act::Moot { .. } | Act::Reprice { .. } => true,
        Act::Add { .. }
        | Act::Update { .. }
        | Act::Reopen { .. }
        | Act::Tend { .. }
        | Act::Situation { .. }
        | Act::Moves { .. }
        | Act::Members { .. }
        | Act::Note { .. } => false,
    }
}

/// A card the round may file: the one todo it settles, and what that rests on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Claim {
    pub todo: TodoId,
    pub rests: NonEmpty<Evidence>,
}

impl Claim {
    /// The claim `acts` make for `reasons`, refused unless every part of it is something this
    /// round showed and nobody was asked already.
    pub fn admitted(
        chain: &str,
        round: &Bounded,
        prior: &Prior,
        acts: &[Act],
        reasons: &Reasons,
    ) -> Result<Self, Refusal> {
        let (settling, carrying): (Vec<&Act>, Vec<&Act>) =
            acts.iter().partition(|act| settles(act));
        let [settling] = settling.as_slice() else {
            return refuse(format!(
                "a card of the sweep settles exactly one todo or situation, and this one settles \
                 {}: propose one card for each",
                settling.len()
            ));
        };
        let Some(listed) = round.listed(settling.todo()) else {
            return refuse(format!(
                "the sweep may only act on a todo or a situation it swept, and {} was not among \
                 those shown this round",
                quoted(settling.todo())
            ));
        };
        let reprices = matches!(settling, Act::Reprice { .. });
        let fits = match &listed.todo.subject {
            Subject::Todo(_) => !reprices,
            Subject::Situation { .. } => reprices,
        };
        if !fits {
            return refuse(format!(
                "the sweep may only propose `complete` or `cancel` for a todo and `reprice` for a \
                 situation, never `{}` on {}",
                settling.word(),
                quoted(settling.todo())
            ));
        }
        let todo = &listed.todo.id;
        if prior.settling.contains(todo) {
            return refuse(format!(
                "a card that settles {} already waits for the owner",
                quoted(todo.as_str())
            ));
        }

        let mut rests = Vec::new();
        for source in reasons.sources() {
            match Evidence::of(chain, todo, source) {
                Some(Evidence::Mail(hash)) if !listed.offers(&hash) => {}
                Some(evidence) => {
                    listed.admits(round, prior, &evidence)?;
                    rests.push(evidence);
                }
                None => {}
            }
        }
        let twins: BTreeSet<&str> = rests
            .iter()
            .filter_map(|evidence| match evidence {
                Evidence::Twin(twin) => Some(twin.as_str()),
                Evidence::Mail(_) | Evidence::Over => None,
            })
            .collect();
        if let Some(act) = carrying
            .iter()
            .find(|act| !(twins.contains(act.todo()) && moves_over(act)))
        {
            return refuse(format!(
                "beside the act that settles {}, a card of the sweep may only move over what it \
                 alone says, to the todo its `sources` name as the same: an `update` with \
                 `detail_append` alone, or a `moves` that only adds. It may not `{}` {}",
                quoted(todo.as_str()),
                act.word(),
                quoted(act.todo())
            ));
        }
        let Some(rests) = NonEmpty::of(rests) else {
            return refuse(format!(
                "nothing in `sources` is evidence this round showed for {}: name the \
                 `mail:<hash>` listed under it, or the open todo that asks for the same thing, or \
                 the todo itself when its line says its day is over",
                quoted(todo.as_str())
            ));
        };
        Ok(Claim {
            todo: todo.clone(),
            rests,
        })
    }
}

impl Listed {
    fn offers(&self, hash: &MailHash) -> bool {
        self.mail.iter().any(|candidate| candidate.message == *hash)
    }

    fn admits(&self, round: &Bounded, prior: &Prior, evidence: &Evidence) -> Result<(), Refusal> {
        let todo = quoted(self.todo.id.as_str());
        match evidence {
            Evidence::Mail(_) => Ok(()),
            Evidence::Over => match &self.todo.subject {
                Subject::Todo(Shown { over: Some(_), .. }) => Ok(()),
                Subject::Todo(Shown { over: None, .. }) | Subject::Situation { .. } => {
                    refuse(format!(
                        "the round did not say that the day {todo} names is over, so {todo} is no \
                         evidence for itself"
                    ))
                }
            },
            Evidence::Twin(twin) => {
                let shown = quoted(twin.as_str());
                let other = round.listed(twin.as_str()).map(|other| &other.todo.subject);
                let (Subject::Todo(Shown { apart, .. }), Some(Subject::Todo(_))) =
                    (&self.todo.subject, other)
                else {
                    return refuse(format!(
                        "{shown} is not an open todo this round showed beside {todo}"
                    ));
                };
                if apart.contains(twin) {
                    refuse(format!(
                        "the owner was asked whether {todo} and {shown} are the same, and answered"
                    ))
                } else if prior.settling.contains(twin) || prior.kept.contains(&self.todo.id) {
                    refuse(format!(
                        "a card that waits already closes {shown} or keeps {todo}"
                    ))
                } else {
                    Ok(())
                }
            }
        }
    }
}

/// Whether `act` only adds to its todo what another todo said.
fn moves_over(act: &Act) -> bool {
    match act {
        Act::Moves { moves, due, .. } => {
            due.is_keep()
                && edits(moves).is_ok_and(|edits| {
                    edits.iter().all(|edit| match edit {
                        MoveEdit::Set(_) => true,
                        MoveEdit::Drop(_) => false,
                    })
                })
        }
        Act::Update(Revision { fields, .. }) => {
            !fields.detail_append.is_keep()
                && *fields
                    == TodoPatch {
                        detail_append: fields.detail_append.clone(),
                        ..TodoPatch::default()
                    }
        }
        Act::Add { .. }
        | Act::Complete { .. }
        | Act::Cancel { .. }
        | Act::Moot { .. }
        | Act::Reopen { .. }
        | Act::Tend { .. }
        | Act::Reprice { .. }
        | Act::Situation { .. }
        | Act::Members { .. }
        | Act::Note { .. } => false,
    }
}

fn refuse<T>(why: String) -> Result<T, Refusal> {
    Err(Refusal::bad_request(why))
}
