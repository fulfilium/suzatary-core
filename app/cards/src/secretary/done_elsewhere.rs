//! A card stands while it still needs its person. A rule reads one standing card against the
//! records, and a card closes when some rule finds it settled, so the order of [`RULES`] never
//! changes which cards close, and a second walk over the same records closes nothing.

use std::collections::BTreeSet;

use prodrome_data::instant::{Instant, instant_of};
use suzatary_base::capability::Datetime;
use suzatary_base::refusal::Refusal;
use suzatary_base::zone::Zone;
use suzatary_google::calendar::effect::Calendar;
use suzatary_inbox::secretary::inbox;
use suzatary_inbox::secretary::inbox::{Object, ProposalId};
use suzatary_inbox::secretary::inbox_event::InboxEvent;
use suzatary_inbox::secretary::responded::Withdrawal;
use suzatary_mail::mail::mailbox::Mailbox;
use suzatary_services::repositories::Repositories;
use suzatary_store::store::Prodrome;

use crate::secretary::{answered, booked, lapsed, merged_patches};

/// What a rule sees of one waiting card.
pub enum Seen {
    /// Needs nothing more: why, as the card's withdrawal says it.
    Closed(Withdrawal),
    /// Still to do, or not this rule's card.
    Waits,
    /// Not looked at, and why.
    Unread(String),
}

/// The records the rules read.
pub struct Records<'a> {
    pub mail: &'a dyn Mailbox,
    /// Every address its person sends from, aliases included.
    pub sends_as: &'a [String],
    pub calendar: &'a dyn Calendar,
    pub repositories: &'a dyn Repositories,
    /// The owner's zone.
    pub zone: Zone,
}

/// One way a record settles a card, read at an instant.
pub type Rule = fn(&Object, &Records<'_>, Instant) -> Seen;

/// Every rule the box asks of a standing card by itself.
pub const RULES: [Rule; 4] = [
    merged_patches::seen,
    lapsed::seen,
    answered::seen,
    booked::seen,
];

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Swept {
    pub closed: Vec<ProposalId>,
    /// Each reason once, however many cards it kept from being read.
    pub unread: BTreeSet<String>,
}

/// Close every waiting card that some rule of `rules` finds settled by `records` at `at`.
pub fn settle(
    inbox: &dyn Prodrome<InboxEvent>,
    rules: &[Rule],
    records: &Records<'_>,
    at: Datetime,
) -> Result<Swept, Refusal> {
    let now = instant_of(at);
    sweep(inbox, at, |card| {
        let mut verdict = Seen::Waits;
        for rule in rules {
            match rule(card, records, now) {
                Seen::Closed(withdrawal) => return Ok(Seen::Closed(withdrawal)),
                Seen::Unread(why) => verdict = Seen::Unread(why),
                Seen::Waits => {}
            }
        }
        Ok(verdict)
    })
}

/// Close every waiting card that `seen` finds needs nothing more. A tapped card is its tap's to
/// end, so it is left alone.
pub fn sweep(
    inbox: &dyn Prodrome<InboxEvent>,
    at: Datetime,
    mut seen: impl FnMut(&Object) -> Result<Seen, Refusal>,
) -> Result<Swept, Refusal> {
    let fold = inbox::fold(inbox)?;
    let mut swept = Swept::default();
    for card in fold.objects().filter(|card| card.untapped()) {
        match seen(card)? {
            Seen::Closed(withdrawal) => {
                if inbox::withdraw_untapped(
                    inbox,
                    &card.id,
                    &suzatary_lines::secretary::transcript::writer(),
                    at,
                    withdrawal,
                )? {
                    swept.closed.push(card.id.clone());
                }
            }
            Seen::Waits => {}
            Seen::Unread(why) => {
                swept.unread.insert(why);
            }
        }
    }
    Ok(swept)
}
