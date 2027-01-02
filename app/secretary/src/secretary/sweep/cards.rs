//! The standing cards with mail later than their filing, which the round may end.

use std::collections::BTreeSet;

use prodrome_data::instant::instant_of;
use suzatary_base::capability::Datetime;
use suzatary_base::reference::{ProposalRef, Reference};
use suzatary_base::refusal::Refusal;
use suzatary_cards::secretary::named_thread;
use suzatary_held::mail_error::MailError;
use suzatary_inbox::secretary::acts::Act as BoxAct;
use suzatary_inbox::secretary::calendar_insert::CalendarInsert;
use suzatary_inbox::secretary::changes::Act;
use suzatary_inbox::secretary::inbox::Object;
use suzatary_inbox::secretary::inbox_reading::Words;
use suzatary_inbox::secretary::proposal::Proposal;
use suzatary_mail::mail::mailbox::Mailbox;
use suzatary_mail::mail::{MailMessage, mailed};
use suzatary_triage::mail::corpus::Corpus;

use super::candidates::{self, Candidate, Match};

/// One standing, untapped card, with the later mail of its own thread and people.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Card {
    pub reference: ProposalRef,
    /// What it proposes, why, and what it rests on, as the round reads it.
    pub said: String,
    pub filed: Datetime,
    pub mail: Vec<Candidate>,
}

/// Every untapped card that a mail could settle, each with its later mail. A card whose mail
/// record does not read is left out.
///
/// # Errors
/// A search the corpus refuses.
pub(crate) fn standing<'o>(
    objects: impl Iterator<Item = &'o Object>,
    mail: &dyn Mailbox,
    corpus: &dyn Corpus,
    now: Datetime,
) -> Result<Vec<Card>, Refusal> {
    let own: BTreeSet<String> = mail
        .addresses()
        .iter()
        .map(|address| address.to_lowercase())
        .collect();
    let mut cards = Vec::new();
    for object in objects.filter(|object| object.untapped()) {
        let Some(addressed) = settled_by_mail(&object.asked.proposal) else {
            continue;
        };
        let Some(source) = sourced(object, mail) else {
            continue;
        };
        let people: BTreeSet<String> = source
            .iter()
            .flat_map(|message| message.addressed(&["From", "To", "Cc"]))
            .chain(addressed)
            .filter(|person| !own.contains(person))
            .collect();
        let threads: BTreeSet<&str> = source.iter().map(|one| one.thread.as_str()).collect();
        let queries = threads
            .iter()
            .filter_map(|thread| candidates::of_thread(thread))
            .chain(people.iter().filter_map(|one| candidates::of_sender(one)))
            .collect();
        let mut found = candidates::later(object.at, queries, corpus, now)
            .map_err(|failed| Refusal::internal(failed.to_string()))?;
        // A search names a sender loosely, so the address itself decides.
        found.retain(|one| {
            people.contains(&one.sender)
                || (own.contains(&one.sender) && one.matched == Match::SameThread)
        });
        if !found.is_empty() {
            cards.push(Card {
                reference: object.asked.asked.clone(),
                said: said(object),
                filed: object.at,
                mail: once_each(found),
            });
        }
    }
    Ok(cards)
}

/// The addresses a card writes to or invites, where a mail can settle what it proposes. A card
/// that only closes todos still has to close them, and a memory, a decision or an act on the box
/// itself is settled by no mail.
fn settled_by_mail(proposal: &Proposal) -> Option<BTreeSet<String>> {
    let written = |to: &[String], cc: &[String]| mailed(to.iter().chain(cc).map(String::as_str));
    match proposal {
        Proposal::Email(draft) => Some(written(&draft.to, &draft.cc)),
        Proposal::Forward(forward) => Some(written(&forward.to, &forward.cc)),
        Proposal::Changes(changeset) => changeset
            .acts()
            .iter()
            .any(|act| !closes(act))
            .then(BTreeSet::new),
        Proposal::Act(act) => booked(act),
        Proposal::Remember { .. } | Proposal::Decide(_) => None,
    }
}

/// Whom a calendar event invites: the one act whose event a mail can call off or report over.
fn booked(act: &BoxAct) -> Option<BTreeSet<String>> {
    match act {
        BoxAct::CalendarEvent(CalendarInsert { event, .. }) => {
            let invited: Vec<String> = event.attendees.iter().map(ToString::to_string).collect();
            Some(mailed(invited.iter().map(String::as_str)))
        }
        BoxAct::Secret { .. }
        | BoxAct::Web { .. }
        | BoxAct::Patch { .. }
        | BoxAct::DriveRead { .. }
        | BoxAct::CodingSession { .. }
        | BoxAct::Device(_)
        | BoxAct::SignIn { .. }
        | BoxAct::SignInCode { .. }
        | BoxAct::UnlockStore { .. }
        | BoxAct::Connect { .. }
        | BoxAct::Disconnect { .. }
        | BoxAct::Grant { .. }
        | BoxAct::AuthCode { .. }
        | BoxAct::Erase { .. }
        | BoxAct::Retract { .. }
        | BoxAct::Afresh { .. }
        | BoxAct::Noise { .. }
        | BoxAct::Restore { .. }
        | BoxAct::Consent(_) => None,
    }
}

fn closes(act: &Act) -> bool {
    match act {
        Act::Complete { .. } | Act::Cancel { .. } | Act::Moot { .. } => true,
        Act::Add(_)
        | Act::Update(_)
        | Act::Reopen { .. }
        | Act::Tend { .. }
        | Act::Reprice { .. }
        | Act::Situation { .. }
        | Act::Moves { .. }
        | Act::Members { .. }
        | Act::Note(_) => false,
    }
}

/// The messages the card was filed from: each source's thread as far as the filing. `None`
/// where the record does not read, or the card names no mail it still holds.
fn sourced(object: &Object, mail: &dyn Mailbox) -> Option<Vec<MailMessage>> {
    let filed = instant_of(object.at);
    let mut messages = Vec::new();
    for source in object.asked.reasons.sources() {
        match named_thread(mail, source) {
            Ok(thread) => messages.extend(
                thread
                    .into_iter()
                    .filter(|message| message.sent().is_some_and(|sent| sent <= filed)),
            ),
            Err(MailError::Absent { .. }) => {}
            Err(MailError::Query(_) | MailError::Unreachable(_)) => return None,
        }
    }
    (!messages.is_empty()).then_some(messages)
}

fn said(object: &Object) -> String {
    let headline = object.asked.proposal.headline(
        |_| Words::Unread,
        suzatary_services::plugin::Release::none(),
    );
    let sources = object
        .asked
        .reasons
        .sources()
        .iter()
        .map(Reference::to_string)
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "{headline}\nwhy: {}\nfrom: {sources}",
        object.asked.reasons.why()
    )
}

/// Each message once, by its best [`Match`].
fn once_each(mut found: Vec<Candidate>) -> Vec<Candidate> {
    found.sort_by(|a, b| {
        a.message
            .as_str()
            .cmp(b.message.as_str())
            .then(a.matched.cmp(&b.matched))
    });
    found.dedup_by(|later, first| later.message == first.message);
    found
}
