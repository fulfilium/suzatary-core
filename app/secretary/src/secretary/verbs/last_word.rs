//! A letter is written only by who has read its thread to the end.

use suzatary_base::reference::Reference;
use suzatary_base::refusal::Refusal;
use suzatary_base::zone::Zone;
use suzatary_cards::secretary::named_thread;
use suzatary_held::mail_error::MailError;
use suzatary_mail::mail::MailMessage;
use suzatary_mail::mail::mailbox::Mailbox;

/// Refuse a letter whose `sources` name a thread and not its newest message. What did not read
/// refuses nothing, and is answered.
pub(super) fn rests_on_last_words(
    mail: &dyn Mailbox,
    zone: Zone,
    sources: &[Reference],
) -> Result<Vec<String>, Refusal> {
    let mut unread = Vec::new();
    for source in sources {
        match named_thread(mail, source) {
            Ok(thread) => {
                if let Some(last) = unnamed_last_word(&thread, sources) {
                    return Err(refusal(last, zone));
                }
            }
            Err(MailError::Absent { .. }) => {}
            Err(failed @ (MailError::Query(_) | MailError::Unreachable(_))) => {
                unread.push(format!("{source}: {failed}"));
            }
        }
    }
    Ok(unread)
}

/// The newest message of `thread`, where `sources` names none as new as it.
fn unnamed_last_word<'t>(
    thread: &'t [MailMessage],
    sources: &[Reference],
) -> Option<&'t MailMessage> {
    let last = thread.iter().max_by_key(|message| message.sent())?;
    let named = |message: &MailMessage| {
        sources.iter().any(|source| {
            matches!(source, Reference::Mail { hash } if message.row.hash.starts_with(hash.as_str()))
        })
    };
    (!thread
        .iter()
        .any(|message| message.sent() == last.sent() && named(message)))
    .then_some(last)
}

fn refusal(last: &MailMessage, zone: Zone) -> Refusal {
    let when = last.sent().map_or_else(
        || "with no date".to_owned(),
        |sent| format!("on {}", zone.wall(sent).format("%Y-%m-%d %H:%M")),
    );
    Refusal::bad_request(format!(
        "a letter rests on the last word of its thread, and `sources` does not name it: {} wrote \
         it {when}. Read mail:{hash}, then propose again with it among `sources`.",
        last.row.sender,
        hash = last.row.hash,
    ))
}
