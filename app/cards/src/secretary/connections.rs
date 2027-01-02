//! The rule over the connections: what each one's standing owes, filed by the box with no model
//! asked.

use crate::secretary::noticed::Owed;
use suzatary_base::capability::Clock;
use suzatary_base::capability::Datetime;
use suzatary_base::reference::{ProposalRef, Reference};
use suzatary_base::refusal::Refusal;
use suzatary_connect::connect::{Checked, Connection, Declared, Group, Seen, Step, Table};
use suzatary_connect::secrets::{SecretState, Secrets};
use suzatary_health::health::plugin::{Origin, PluginName};
use suzatary_inbox::secretary::acts::{Act, signs_in_for};
use suzatary_inbox::secretary::inbox;
use suzatary_inbox::secretary::inbox_event::InboxEvent;
use suzatary_inbox::secretary::proposal::{Proposal, Reasons};
use suzatary_inbox::secretary::proposer::Proposer;
use suzatary_inbox::secretary::responded::{Done, Responded};
use suzatary_inbox::secretary::slot_consent::SlotConsent;
use suzatary_lines::secretary::conversations::Conversations;
use suzatary_mail::mail::address::EmailAddress;
use suzatary_mail::mail::slot::Slot;
use suzatary_services::plugin::Release;
use suzatary_store::store::Prodrome;

#[must_use]
pub fn owed(declared: &Declared, secrets: &dyn Secrets, inbox: &inbox::Fold) -> Owed {
    let secret = |_: &str| SecretState::Set;
    let grants = |bundle: Option<&PluginName>, email: &EmailAddress| {
        (declared.signing(bundle, email))
            .map(|account| secrets.mail_grants(&account))
            .unwrap_or_default()
    };
    let signins = declared
        .connections()
        .into_values()
        .flat_map(|connection| {
            let unmet = connection.unmet(&Seen {
                secret: &secret,
                grants: &grants,
                checked: Checked::Never,
                reach: &suzatary_connect::connect::PLAIN,
            });
            // One sign-in card at a time.
            let reads = !unmet.iter().any(|step| {
                matches!(
                    step,
                    Step::Consent {
                        slot: Slot::Imap,
                        ..
                    }
                )
            });
            let code_client_first = unmet.iter().any(|step| matches!(step, Step::Client { .. }));
            unmet.into_iter().filter(move |step| match step {
                Step::Consent { slot, .. } => *slot == Slot::Imap || reads,
                Step::Grant { .. } => !code_client_first,
                Step::Secret { .. }
                | Step::Client { .. }
                | Step::SignIn
                | Step::Terminal { .. } => true,
            })
        })
        .filter_map(|step| card(step, declared, inbox));
    let tapped = inbox
        .objects()
        .filter(|object| object.asked.proposer == Proposer::Box && object.reading.performs())
        .filter_map(|object| {
            unmet(
                (declared, secrets),
                inbox,
                &object.asked.proposal,
                &object.asked.reasons,
            )
        });
    signins.chain(tapped).fold(Owed::default(), Owed::then)
}

/// A card of the box's that a tap asked for, owed while what it asks is unmet.
fn unmet(
    (declared, secrets): (&Declared, &dyn Secrets),
    inbox: &inbox::Fold,
    proposal: &Proposal,
    reasons: &Reasons,
) -> Option<Owed> {
    let asked = || Owed::one(proposal.clone(), reasons.why());
    match proposal {
        Proposal::Act(Act::AuthCode { grant, account }) => declaring(declared, grant, account)
            .and_then(|bundle| declared.signing(Some(bundle), account))
            .is_some_and(|held| !secrets.mail_grants(&held).account.held)
            .then(asked),
        Proposal::Act(Act::Consent(SlotConsent { slot, account })) => (declared.accounts)
            .named(account.as_str())
            .is_some_and(|held| !secrets.mail_grants(held).holds(*slot))
            .then(asked),
        Proposal::Act(Act::Disconnect { connection }) => {
            let (link, card) = pasted(declared, inbox, reasons)?;
            (link == *connection).then(|| retiring(link, card))
        }
        Proposal::Act(Act::Grant { plugin, origin }) => outside(declared, plugin, origin)
            .then(|| Owed::one(proposal.clone(), asking(plugin, origin, &declared.release))),
        Proposal::Act(Act::Connect { connection }) => declared
            .holding(connection)
            .is_none()
            .then(|| Owed::one(proposal.clone(), connecting(connection))),
        Proposal::Act(
            Act::Secret { .. }
            | Act::Web { .. }
            | Act::Patch { .. }
            | Act::DriveRead { .. }
            | Act::CodingSession { .. }
            | Act::Device(_)
            | Act::SignIn { .. }
            | Act::SignInCode { .. }
            | Act::UnlockStore { .. }
            | Act::Erase { .. }
            | Act::Retract { .. }
            | Act::Afresh { .. }
            | Act::CalendarEvent(_)
            | Act::Noise { .. }
            | Act::Restore { .. },
        )
        | Proposal::Email(_)
        | Proposal::Forward(_)
        | Proposal::Changes(_)
        | Proposal::Remember { .. }
        | Proposal::Decide(_) => None,
    }
}

/// The declared link a card of the box's rests on, and the card its sources name for it.
fn pasted(
    declared: &Declared,
    inbox: &inbox::Fold,
    reasons: &Reasons,
) -> Option<(Connection, ProposalRef)> {
    reasons.sources().iter().find_map(|source| {
        let Reference::Proposal(card) = source else {
            return None;
        };
        let asked = inbox.objects().find(|object| object.asked.asked == *card)?;
        let Proposal::Act(Act::Secret { name, .. }) = &asked.asked.proposal else {
            return None;
        };
        declared
            .connections()
            .into_values()
            .find(|link| {
                matches!(link.template().table, Table::Link(_))
                    && link.secrets().first() == Some(name)
            })
            .map(|link| (link, card.clone()))
    })
}

fn retiring(link: Connection, pasted: ProposalRef) -> Owed {
    let why = format!(
        "{} is a Google account's calendar, which the box reads through that account's sign-in \
         with Google, so its link is not needed.",
        suzatary_base::spelling::capitalised(&link.called())
    );
    Owed::one(Proposal::Act(Act::Disconnect { connection: link }), why).about(&[pasted.into()])
}

/// The box's card for a connection's unmet `step`.
fn card(step: Step, declared: &Declared, inbox: &inbox::Fold) -> Option<Owed> {
    match step {
        Step::Consent { slot, account } => Some(signing_in(
            inbox,
            Act::Consent(SlotConsent {
                slot,
                account: account.clone(),
            }),
            (Group::Mail, &account, &declared.release),
            slot.why_asked(&account),
        )),
        Step::Grant { account, bundle } => {
            let (grant, _) = code_grant(declared, &bundle, &account)?;
            // A table that names its own account is signed in for its calendar, not its mail.
            let group = match declared.signed_in(&bundle, &account)?.account() {
                Some(_) => Group::Calendar,
                None => Group::Mail,
            };
            Some(signing_in(
                inbox,
                Act::AuthCode {
                    grant: grant.name().to_string(),
                    account: account.clone(),
                },
                (group, &account, &declared.release),
                match signs_in_for(grant.name().as_str(), &declared.release) {
                    Some(what) => format!(
                        "the {what} of {account} is connected and its sign-in to its provider is \
                         not kept yet"
                    ),
                    None => format!(
                        "{account} is connected and its sign-in to its provider is not kept yet"
                    ),
                },
            ))
        }
        // The client's two secrets are settable names, so the secret rule asks for each.
        Step::Secret { .. } | Step::Client { .. } | Step::SignIn | Step::Terminal { .. } => None,
    }
}

/// The authorization-code grant the table of `bundle` that holds the sign-in of `email` declares.
pub(super) fn code_grant<'a>(
    declared: &'a Declared,
    bundle: &PluginName,
    email: &EmailAddress,
) -> Option<(
    &'a suzatary_services::plugin::Grant,
    &'a suzatary_grant::AuthCode,
)> {
    declared
        .signed_in(bundle, email)?
        .allowed()
        .auth_code_grant()
}

/// The bundle of the table that holds the sign-in of `email` and declares `grant`.
fn declaring<'a>(
    declared: &'a Declared,
    grant: &str,
    email: &EmailAddress,
) -> Option<&'a PluginName> {
    (declared.plugins.iter())
        .map(|table| table.pin().from.bundle())
        .find(|bundle| {
            code_grant(declared, bundle, email)
                .is_some_and(|(held, _)| held.name().as_str() == grant)
        })
}

fn signing_in(
    inbox: &inbox::Fold,
    act: Act,
    (group, account, release): (Group, &EmailAddress, &Release),
    why: String,
) -> Owed {
    let connect = connected(inbox, (group, account, release));
    Owed::one(Proposal::Act(act), why)
        .since(connect.as_ref().map(|(at, _)| *at))
        .about(
            &connect
                .map(|(_, card)| card.into())
                .into_iter()
                .collect::<Vec<_>>(),
        )
}

/// When `account`'s connection in `group` was last made from a card, and that card.
fn connected(
    inbox: &inbox::Fold,
    (group, account, release): (Group, &EmailAddress, &Release),
) -> Option<(Datetime, ProposalRef)> {
    inbox
        .objects()
        .filter(|object| match &object.asked.proposal {
            Proposal::Act(Act::Connect { connection }) => {
                // A card holds a bundle's connection by name: its group is the release's to say.
                connection.clone().shipped(release).is_ok_and(|connection| {
                    let key = connection.key();
                    key.group == group && key.name.eq_ignore_ascii_case(account.as_str())
                })
            }
            _ => false,
        })
        .filter_map(|object| match object.reading.shown() {
            Some(answer) if matches!(answer.response, Responded::Done(Done::Acted { .. })) => {
                Some((answer.at, object.asked.asked.clone()))
            }
            _ => None,
        })
        .max_by_key(|(at, _)| *at)
}

fn outside(declared: &Declared, plugin: &PluginName, origin: &Origin) -> bool {
    declared
        .plugins
        .iter()
        .any(|manifest| manifest.name() == plugin && !manifest.allowed().allows(origin))
}

fn asking(plugin: &PluginName, origin: &Origin, release: &Release) -> String {
    format!(
        "The link is served from {origin}, which {} may not reach yet.",
        suzatary_connect::connect::plugin_called(plugin.as_str(), release)
    )
}

fn connecting(connection: &suzatary_connect::connect::Connection) -> String {
    format!(
        "A link to a calendar of {} was pasted, and the box reads a Google account's calendars \
         through its sign-in with Google, never by a link.",
        connection.key().name
    )
}

pub type Filer<'a> = (
    Conversations<'a>,
    &'a dyn Prodrome<InboxEvent>,
    &'a dyn Clock,
);

/// File the box's card asking to let `plugin`, a bundle of `release`, reach `origin`, naming the
/// tapped card it was asked on.
pub fn grant(
    to: Filer<'_>,
    asked: &ProposalRef,
    plugin: &PluginName,
    origin: &Origin,
    release: &Release,
) -> Result<(), Refusal> {
    tapped(
        to,
        Owed::one(
            Proposal::Act(Act::Grant {
                plugin: plugin.clone(),
                origin: origin.clone(),
            }),
            asking(plugin, origin, release),
        )
        .about(&[asked.clone().into()]),
    )
}

/// File the box's card asking to remove `link`, a Google calendar's link.
pub fn retire(to: Filer<'_>, link: Connection, pasted: &ProposalRef) -> Result<(), Refusal> {
    tapped(to, retiring(link, pasted.clone()))
}

/// File the box's card asking to sign `calendar` in, whose link was pasted.
pub fn sign_in(to: Filer<'_>, calendar: Connection, pasted: &ProposalRef) -> Result<(), Refusal> {
    let why = connecting(&calendar);
    tapped(
        to,
        Owed::one(
            Proposal::Act(Act::Connect {
                connection: calendar,
            }),
            why,
        )
        .about(&[pasted.clone().into()])
        .again(),
    )
}

/// File `owed`, a card a tap asked for; the next filing holds it while [`unmet`] owes it.
fn tapped((conversations, inbox, clock): Filer<'_>, owed: Owed) -> Result<(), Refusal> {
    let now = clock.now();
    // Each paste is the owner asking again: a grant's episode starts now, and a sign-in says
    // `again`. A disconnection is its content alone, so one dismissed stays dismissed.
    let owed = owed.since(now).holding();
    owed.file(conversations, inbox, now).map(|_| ())
}

#[cfg(test)]
mod tests {
    use suzatary_inbox::secretary::proposer::Proposer;
    use suzatary_inbox::secretary::responded::Performed;
    use suzatary_stores::stores::InMemory;

    use super::*;
    use crate::secretary::noticed::owing::{at, filed};

    /// Connecting an address's mail begins no new episode of its calendar's sign-in, so a
    /// calendar sign-in card dismissed before it stays dismissed.
    #[test]
    fn a_connection_begins_the_episode_of_its_own_group_alone() {
        let ada = EmailAddress::new("ada@example.test").expect("an address");
        let store = InMemory::default();
        let mail = Connection::parse("bridge", &["ada@example.test".to_owned()]).expect("mail");
        let card = filed(
            &store,
            Proposer::Secretary,
            ("default", 0),
            Proposal::Act(Act::Connect { connection: mail }),
            "briefing:2026-10-07",
            at(1),
        );
        let owner = prodrome_data::event::Actor::new("ada").expect("an actor");
        let acted = Performed::Done(Done::Acted {
            what: "connected".to_owned(),
        });
        inbox::submit(&store, &card, &owner, at(2), acted).expect("taps");
        let fold = inbox::fold(&store).expect("reads");
        let release = Release::default();
        let begun = |group| connected(&fold, (group, &ada, &release)).map(|(at, _)| at);
        assert_eq!(
            (begun(Group::Mail), begun(Group::Calendar)),
            (Some(at(2)), None)
        );
    }
}
