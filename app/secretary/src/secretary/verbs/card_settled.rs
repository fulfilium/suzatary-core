use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use crate::secretary::{Call, SecretarySurface};
use crate::verb::Verb;
use suzatary_base::reference::{MailHash, ProposalRef, Reference};
use suzatary_base::refusal::{Refusal, shown};
use suzatary_inbox::secretary::inbox;
use suzatary_inbox::secretary::responded::Withdrawal;
use suzatary_lines::secretary::transcript;

/// End one standing card that a later mail settled.
pub struct CardSettled;

#[derive(Deserialize, JsonSchema)]
pub struct CardSettledArgs {
    card: String,
    mail: String,
}

impl CardSettledArgs {
    /// The card and the mail named, each parsed.
    pub(crate) fn asked(&self) -> Result<(ProposalRef, MailHash), Refusal> {
        let card = self
            .card
            .trim()
            .parse()
            .map_err(|failed| Refusal::bad_request(format!("card: {failed}")))?;
        match self.mail.trim().parse() {
            Ok(Reference::Mail { hash }) => Ok((card, hash)),
            _ => Err(Refusal::bad_request("mail: name it as `mail:<hash>`")),
        }
    }
}

impl Verb for CardSettled {
    type Surface = SecretarySurface;
    type Args = CardSettledArgs;
    type Answer = Value;
    const NAME: &'static str = "card_settled";
    const DESCRIPTION: &'static str = "END one standing card that a later mail has settled, so it \
        leaves the person's Inbox unperformed, as done another way. `card` is its reference \
        (`proposal:<conversation>/<n>`) and `mail` one of the later mails shown for that card \
        (`mail:<hash>`). Only when that mail SAYS the thing is over: cancelled, moved, already \
        done. When in doubt, leave it: a card left costs one tap. A card the person has tapped \
        is theirs.";

    fn run(call: &Call<'_>, args: CardSettledArgs) -> Result<Value, Refusal> {
        let (card, mail) = args.asked()?;
        let caps = call.caps;
        let message = caps
            .mail
            .message(mail.as_str())
            .map_err(|failed| Refusal::not_found(format!("mail: {failed}")))?;
        let sent = message
            .sent()
            .ok_or_else(|| Refusal::not_found("mail: it is dated nowhere"))?;
        let what = format!(
            "the mail \"{}\" of {}, from {}, says it is settled",
            message.row.subject,
            call.deployment.zone.day(sent),
            message.row.sender,
        );
        let standing = || {
            Refusal::not_found(format!(
                "{} is no card that stands untapped",
                shown(&args.card)
            ))
        };
        let id = inbox::fold(caps.inbox)?
            .objects()
            .find(|object| object.asked.asked == card)
            .map(|object| object.id.clone())
            .ok_or_else(standing)?;
        let ended = inbox::withdraw_untapped(
            caps.inbox,
            &id,
            &transcript::writer(),
            caps.clock.now(),
            Withdrawal::DoneElsewhere { what: what.clone() },
        )?;
        if !ended {
            return Err(standing());
        }
        Ok(json!({ "ended": card.to_string(), "what": what }))
    }
}
