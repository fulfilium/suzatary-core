//! A coding session's lines in its conversation: each change is an [`Entry::Coding`] line
//! and a [`Spoken::act`], so the secretary reads what became of the session it proposed.

use suzatary_base::capability::Datetime;
use suzatary_base::conversation_id::ConversationId;
use suzatary_base::reference::{ProposalRef, Reference};
use suzatary_base::refusal::Refusal;
use suzatary_conversations::secretary::store::Entry;
use suzatary_inbox::coding::{Fired, Seen, Session, Step};
use suzatary_inbox::secretary::stamp::stamp;
use suzatary_lines::secretary::conversations;
use suzatary_lines::secretary::conversations::Conversations;
use suzatary_lines::secretary::spoken::Spoken;

/// A coding session, and the proposal that started it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Advanced {
    pub proposal: ProposalRef,
    pub session: Session,
}

/// Every session still waiting on a branch: fired or reported.
pub fn waiting(conversations: Conversations<'_>) -> Result<Vec<Advanced>, Refusal> {
    Ok(conversations::list(conversations)?
        .into_iter()
        .flat_map(|stored| {
            stored
                .coding
                .into_iter()
                .filter(|(_, session)| {
                    matches!(session, Session::Fired { .. } | Session::Reported { .. })
                })
                .map(move |(index, session)| Advanced {
                    proposal: ProposalRef {
                        conversation: stored.id.clone(),
                        index,
                    },
                    session,
                })
        })
        .collect())
}

/// What `suzatary coding poll --explain` prints.
#[must_use]
pub fn explained(waiting: &[Advanced], seen: &[Seen]) -> Vec<String> {
    let mut lines = vec![format!("{} waiting session(s):", waiting.len())];
    lines.extend(waiting.iter().map(|advanced| {
        let link = match &advanced.session {
            Session::Fired { link, .. } => format!(", link {link}"),
            Session::Reported { .. } | Session::Merged { .. } | Session::Dropped { .. } => {
                String::new()
            }
        };
        format!(
            "  {} proposal {}: {} {}{link}",
            advanced.proposal.conversation,
            advanced.proposal.index,
            advanced.session.word(),
            advanced.session.id()
        )
    }));
    lines.push(format!("{} branch(es) seen:", seen.len()));
    lines.extend(seen.iter().map(|found| {
        format!(
            "  {} at {}{}",
            found.branch,
            found.tip.short(),
            if found.merged { ", merged" } else { "" }
        )
    }));
    lines.push("how the poll reads each:".to_owned());
    lines.extend(waiting.iter().map(|advanced| {
        format!(
            "  {} proposal {}: {}",
            advanced.proposal.conversation,
            advanced.proposal.index,
            suzatary_inbox::coding::read(&advanced.session, seen)
        )
    }));
    lines
}

/// The tap fired a session: its first line, and the act the secretary reads.
pub fn fired(
    conversations: Conversations<'_>,
    id: &ConversationId,
    index: usize,
    fired: Fired,
    at: Datetime,
) -> Result<Session, Refusal> {
    let text = format!(
        "the coding session of proposal {index} started; its branch carries the link {}",
        fired.link
    );
    let session = Session::Fired {
        id: fired.id,
        url: fired.url,
        link: fired.link,
        at: stamp(at),
    };
    written(conversations, id, index, &session, at, text)?;
    Ok(session)
}

/// Steps every waiting session by what `seen` shows and answers the sessions it moved.
pub fn advance(
    conversations: Conversations<'_>,
    seen: &[Seen],
    now: Datetime,
) -> Result<Vec<Advanced>, Refusal> {
    let mut moved = Vec::new();
    for Advanced { proposal, session } in waiting(conversations)? {
        let Some(step) = suzatary_inbox::coding::next(&session, seen) else {
            continue;
        };
        let text = match &step {
            Step::Report { branch, .. } => {
                format!(
                    "the coding session of proposal {} reported on {branch}",
                    proposal.index
                )
            }
            Step::Merge { sha } => format!(
                "the coding session of proposal {} is merged at {}",
                proposal.index,
                sha.short()
            ),
            Step::Drop { reason } => {
                format!(
                    "the coding session of proposal {} was dropped: {reason}",
                    proposal.index
                )
            }
        };
        let next = session
            .step(step)
            .map_err(|refused| Refusal::internal(refused.to_string()))?;
        written(
            conversations,
            &proposal.conversation,
            proposal.index,
            &next,
            now,
            text,
        )?;
        moved.push(Advanced {
            proposal,
            session: next,
        });
    }
    Ok(moved)
}

/// The owner let a session go, with the reason given, as `by` (the gate's actor).
///
/// # Errors
/// An empty reason, no session for that proposal, one already ended, or the store's failures.
pub fn dropped(
    conversations: Conversations<'_>,
    id: &ConversationId,
    index: usize,
    by: &prodrome_data::event::Actor,
    reason: &str,
    at: Datetime,
) -> Result<Session, Refusal> {
    let reason = reason.trim();
    if reason.is_empty() {
        return Err(Refusal::bad_request(
            "reason says why the session is dropped",
        ));
    }
    let session = started(conversations, id, index)?
        .step(Step::Drop {
            reason: reason.to_owned(),
        })
        .map_err(|refused| Refusal::conflict(refused.to_string()))?;
    written(
        conversations,
        id,
        index,
        &session,
        at,
        format!(
            "{} dropped the coding session of proposal {index}: {reason}",
            suzatary_base::spelling::capitalised(by.as_str())
        ),
    )?;
    Ok(session)
}

/// The session proposal `index` started, as it stands.
///
/// # Errors
/// [`Refusal::not_found`] when that proposal started none.
pub fn started(
    conversations: Conversations<'_>,
    id: &ConversationId,
    index: usize,
) -> Result<Session, Refusal> {
    conversations::read(conversations, id)?
        .coding
        .remove(&index)
        .ok_or_else(|| {
            Refusal::not_found(format!(
                "proposal {index} of {id} started no coding session"
            ))
        })
}

/// One session line and the act turn beside it.
fn written(
    conversations: Conversations<'_>,
    id: &ConversationId,
    index: usize,
    session: &Session,
    at: Datetime,
    text: String,
) -> Result<(), Refusal> {
    conversations::append(
        conversations,
        id,
        &Entry::Coding {
            at,
            proposal: index,
            session: session.clone(),
        },
    )?;
    conversations::append(
        conversations,
        id,
        &Entry::Said {
            at,
            turn: Spoken::act(
                text,
                vec![Reference::Proposal(ProposalRef {
                    conversation: id.clone(),
                    index,
                })],
            ),
            by: None,
        },
    )
}
