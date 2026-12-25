use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::agent::{Call, TriageSurface, refused};
use crate::verb::Verb;
use suzatary_base::reference::Reference;
use suzatary_base::refusal::{Refusal, shown};
use suzatary_inbox::secretary::proposal::Reasons;
use suzatary_mail::mail::mailbox::{Mailbox, Query};

/// Ask the owner to leave a held message's sender out of triage.
pub struct NoiseAdd;

#[derive(Deserialize, JsonSchema)]
pub struct NoiseAddArgs {
    hash: String,
    why: String,
}

impl Verb for NoiseAdd {
    type Surface = TriageSurface;
    type Args = NoiseAddArgs;
    type Answer = Value;
    const NAME: &'static str = "noise_add";
    const DESCRIPTION: &'static str = "Propose leaving every later message from one sender out of \
        triage. `hash` is the canonical hash of a message `new` lists or one you have marked; its \
        sender is the one proposed, never an address you name. Call it before or after `mark`. \
        Nothing changes until the owner taps the card this files. `why` is REQUIRED: one \
        sentence the owner reads first. No card is filed for an address the owner has written to, \
        nor for a sender the owner has answered about.";

    fn run(call: &Call<'_>, args: NoiseAddArgs) -> Result<Value, Refusal> {
        let row = call
            .caps
            .corpus
            .message(&args.hash)
            .map_err(|e| refused(&e))?
            .ok_or_else(|| {
                Refusal::not_found(format!(
                    "the box holds no message with the hash {}: noise_add takes the hash of a \
                     message `new` lists, queued or marked",
                    shown(&args.hash)
                ))
            })?;
        let source = format!("mail:{}", row.hash)
            .parse::<Reference>()
            .map_err(|failed| Refusal::bad_request(failed.to_string()))?;
        let reasons = Reasons::new(args.why, vec![source])
            .map_err(|failed| Refusal::bad_request(failed.to_string()))?;
        if wrote_to(call.caps.mail, &row.sender)? {
            return Ok(json!({
                "filed": null,
                "sender": row.sender,
                "next": "No card: the owner has written to this address, so it is not offered to \
                         be ignored. Do not propose it again.",
            }));
        }
        let card = call.cards.file_noise(
            call.caps.clock.now(),
            &row.sender,
            row.hash.clone(),
            reasons,
        )?;
        Ok(json!({
            "filed": card.to_string(),
            "sender": row.sender,
            "next": "Filed as a card in the owner's Inbox. The sender is still triaged until he \
                     taps it; mark this message as you would any other.",
        }))
    }
}

/// Whether any of the owner's accounts has sent mail to `address`, by To, Cc or Bcc.
///
/// # Errors
/// [`Refusal::internal`] where the sent mail cannot be searched: unread is not unwritten.
fn wrote_to(mail: &dyn Mailbox, address: &str) -> Result<bool, Refusal> {
    let quoted = |text: &str| format!("\"{}\"", text.replace('"', "\"\""));
    let own: Vec<String> = mail
        .addresses()
        .iter()
        .map(|own| format!("from:{}", quoted(own)))
        .collect();
    let unread = |why: &str| {
        Refusal::internal(format!(
            "no card: the sent mail could not be read, to see whether the owner has written to \
             this sender ({why}); do not propose it this round"
        ))
    };
    if address.is_empty() || own.is_empty() {
        return Err(unread("there is no address of the sender or of the owner"));
    }
    let query = Query::new(format!("to:{} and ({})", quoted(address), own.join(" or ")))
        .map_err(|failed| unread(&failed.to_string()))?;
    let sent = mail
        .search(&query, None, 1, None)
        .map_err(|failed| unread(&failed.to_string()))?;
    Ok(!sent.is_empty())
}
