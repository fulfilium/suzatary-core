//! An email card is done another way once its person has written, after it was filed, to one of
//! its recipients in a thread its sources name.

use std::collections::BTreeSet;

use prodrome_data::instant::{Instant, instant_of};
use suzatary_base::reference::Reference;
use suzatary_held::mail_error::MailError;
use suzatary_inbox::secretary::inbox::Object;
use suzatary_inbox::secretary::proposal::Proposal;
use suzatary_inbox::secretary::responded::Withdrawal;
use suzatary_mail::mail::mailbox::Mailbox;
use suzatary_mail::mail::{MailMessage, mailed};

use crate::secretary::done_elsewhere::{Records, Seen};

/// The newest messages read of each thread; an answer is among a thread's latest.
const THREAD: usize = 200;

pub(crate) fn seen(card: &Object, records: &Records<'_>, _: Instant) -> Seen {
    let (to, cc) = match &card.asked.proposal {
        Proposal::Email(draft) => (&draft.to, &draft.cc),
        Proposal::Forward(forward) => (&forward.to, &forward.cc),
        Proposal::Changes(_) | Proposal::Act(_) | Proposal::Remember(_) | Proposal::Decide(_) => {
            return Seen::Waits;
        }
    };
    let filed = instant_of(card.at);
    let accounts = records.mail.accounts();
    let own: BTreeSet<String> = accounts
        .iter()
        .chain(records.sends_as)
        .map(|address| address.to_lowercase())
        .collect();
    // A reply to all keeps the person's own addresses, which nobody has to answer.
    let recipients: BTreeSet<String> = mailed(to.iter().chain(cc).map(String::as_str))
        .difference(&own)
        .cloned()
        .collect();
    let mut verdict = Seen::Waits;
    for source in card.asked.reasons.sources() {
        let messages = match named_thread(records.mail, source) {
            Ok(messages) => messages,
            // A message the index no longer holds names no thread.
            Err(MailError::Absent { .. }) => continue,
            Err(refused @ (MailError::Query(_) | MailError::Unreachable(_))) => {
                verdict = Seen::Unread(format!("mail: {refused}"));
                continue;
            }
        };
        let answer = messages.iter().find_map(|message| {
            let sent = message.sent()?;
            (sent > filed
                && own.contains(&message.row.sender)
                && !message.addressed(&["To", "Cc"]).is_disjoint(&recipients))
            .then_some((sent, &message.row.subject))
        });
        if let Some((sent, subject)) = answer {
            let day = records.zone.day(sent);
            return Seen::Closed(Withdrawal::DoneElsewhere {
                what: format!("you sent \"{subject}\" on {day}, after this was filed"),
            });
        }
    }
    verdict
}

/// The messages of the thread a source names; none where it names no mail.
///
/// # Errors
/// The mail record does not read, or no longer holds the message named.
pub fn named_thread(mail: &dyn Mailbox, source: &Reference) -> Result<Vec<MailMessage>, MailError> {
    let thread = match source {
        Reference::Mail { hash } => mail.message(hash.as_str())?.thread,
        Reference::Thread { id } => id.as_str().to_owned(),
        Reference::Todo(_)
        | Reference::Global(_)
        | Reference::Briefing { .. }
        | Reference::Proposal(_)
        | Reference::Batch { .. }
        | Reference::Target(_) => return Ok(Vec::new()),
    };
    mail.thread(&thread, THREAD)
}
