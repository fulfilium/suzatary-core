//! The rule over the connections: what each one's standing owes, filed by the box with no model
//! asked.

use crate::secretary::noticed::Owed;
use suzatary_base::capability::Clock;
use suzatary_base::capability::Datetime;
use suzatary_base::reference::{ProposalRef, Reference};
use suzatary_base::refusal::Refusal;
use suzatary_connect::connect::{Checked, Connection, Declared, Group, Params, Seen, Step, Table};
use suzatary_connect::secrets::{SecretState, Secrets};
use suzatary_google::calendar::Provider;
use suzatary_google::google::{Held, Scope, Scopes};
use suzatary_health::health::plugin::{Origin, PluginName};
use suzatary_inbox::secretary::acts::Act;
use suzatary_inbox::secretary::inbox;
use suzatary_inbox::secretary::inbox_event::InboxEvent;
use suzatary_inbox::secretary::proposal::{Proposal, Reasons};
use suzatary_inbox::secretary::proposer::Proposer;
use suzatary_inbox::secretary::responded::{Done, Responded};
use suzatary_lines::secretary::conversations::Conversations;
use suzatary_mail::mail::account::Sync;
use suzatary_mail::mail::address::EmailAddress;
use suzatary_mail::mail::slot::Slot;
use suzatary_services::plugin::Release;
use suzatary_store::store::Prodrome;

/// What the rule reads of a deployment's Google accounts.
#[derive(Debug, Clone, Copy)]
pub struct Google<'a> {
    /// Whether the box's Google Cloud client is stored, its id and its secret both.
    pub client: SecretState,
    /// The box's callback, if the app's URL allows one.
    pub redirect: Option<&'a suzatary_google::google::RedirectUri>,
}

#[must_use]
pub fn owed(
    declared: &Declared,
    secrets: &dyn Secrets,
    google: Google<'_>,
    inbox: &inbox::Fold,
) -> Owed {
    let secret = |name: &str| match name {
        suzatary_google::google::CLIENT_ID | suzatary_google::google::CLIENT_SECRET => {
            google.client
        }
        _ => SecretState::Set,
    };
    let signed_in = |email: &EmailAddress| {
        declared
            .accounts
            .iter()
            .find(|account| account.email.as_str() == email.as_str())
            .is_some_and(|account| match account.sync {
                Sync::Google => matches!(secrets.google_grant(email), Held::Signed(_)),
                // A calendar's grant alone has not moved a lieer account's mail.
                Sync::Gmail => matches!(
                    secrets.google_grant(email),
                    Held::Signed(parts) if parts.contains(Scope::Mail)
                ),
                Sync::Proton(_) | Sync::Plugin(_) => secrets.mail_grants(account).imap,
            })
    };
    let held = |slot: Slot, email: &EmailAddress| {
        declared
            .accounts
            .iter()
            .find(|account| account.email.as_str() == email.as_str())
            .is_some_and(|account| secrets.mail_grants(account).holds(slot))
    };
    let grants = |email: &EmailAddress| {
        declared
            .accounts
            .iter()
            .find(|account| account.email.as_str() == email.as_str())
            .map(|account| secrets.mail_grants(account))
            .unwrap_or_default()
    };
    let granted = |email: &EmailAddress| grants(email).account.held;
    let client = |email: &EmailAddress| grants(email).account.client;
    let signins = declared
        .connections()
        .into_values()
        .chain(moving(declared, inbox))
        .flat_map(|connection| {
            let unmet = connection.unmet(&Seen {
                secret: &secret,
                signed_in: &signed_in,
                held: &held,
                granted: &granted,
                client: &client,
                checked: Checked::Never,
                reach: &suzatary_connect::connect::PLAIN,
            });
            // One sign-in card at a time; a sign-in with Google needs the client first.
            let reads = !unmet.iter().any(|step| {
                matches!(
                    step,
                    Step::Consent {
                        slot: Slot::Imap,
                        ..
                    }
                )
            });
            let client_first = unmet.contains(&Step::GoogleClient);
            let code_client_first = unmet.iter().any(|step| matches!(step, Step::Client { .. }));
            unmet.into_iter().filter(move |step| match step {
                Step::Consent { slot, .. } => *slot == Slot::Imap || reads,
                Step::AuthCode { .. } => !client_first,
                Step::Grant { .. } => !code_client_first,
                Step::Secret { .. }
                | Step::Client { .. }
                | Step::GoogleClient
                | Step::SignIn
                | Step::Terminal { .. } => true,
            })
        })
        .filter_map(|step| card(step, (declared, google), inbox));
    let tapped = inbox
        .objects()
        .filter(|object| object.asked.proposer == Proposer::Box && object.reading.performs())
        .filter_map(|object| {
            unmet(
                (declared, secrets, google),
                inbox,
                &object.asked.proposal,
                &object.asked.reasons,
            )
        });
    signins
        .chain(lacking(declared, secrets, inbox))
        .chain(tapped)
        .chain(read_through(declared, secrets, inbox))
        .fold(Owed::default(), Owed::join)
}

/// A card of the box's that a tap asked for, owed while what it asks is unmet.
fn unmet(
    (declared, secrets, google): (&Declared, &dyn Secrets, Google<'_>),
    inbox: &inbox::Fold,
    proposal: &Proposal,
    reasons: &Reasons,
) -> Option<Owed> {
    let asked = || Owed::one(proposal.clone(), reasons.why());
    let google_account = |account: Option<&EmailAddress>| {
        declared.accounts.iter().any(|held| {
            matches!(held.sync, Sync::Google | Sync::Gmail)
                && account.is_none_or(|account| held.email.as_str() == account.as_str())
        })
    };
    match proposal {
        Proposal::Act(Act::GoogleClient { .. }) => {
            (google_account(None) && !google.client.is_set()).then(asked)
        }
        Proposal::Act(Act::GoogleSignIn { account, scopes }) => (google_account(Some(account))
            && match secrets.google_grant(account) {
                Held::Signed(parts) => scopes.missing(&parts).is_some(),
                Held::NotSignedIn => true,
            })
        .then(asked),
        Proposal::Act(Act::AuthCode { account, .. }) => declared
            .accounts
            .iter()
            .find(|held| held.email.as_str() == account.as_str())
            .is_some_and(|held| !secrets.mail_grants(held).account.held)
            .then(asked),
        Proposal::Act(Act::Consent { slot, account }) => declared
            .accounts
            .iter()
            .find(|held| held.email.as_str() == account.as_str())
            .is_some_and(|held| !secrets.mail_grants(held).holds(*slot))
            .then(asked),
        Proposal::Act(Act::Disconnect { connection }) => {
            let (link, card) = pasted(declared, inbox, reasons)?;
            (link == *connection).then(|| retiring(link, card))
        }
        Proposal::Act(Act::Grant { plugin, origin }) => outside(declared, plugin, origin)
            .then(|| Owed::one(proposal.clone(), asking(plugin, origin, &declared.release))),
        Proposal::Act(Act::Connect { connection }) => {
            let owed = match declared.holding(connection) {
                None => true,
                Some(held) => connection.moves(&held),
            };
            owed.then(|| Owed::one(proposal.clone(), connecting(connection)))
        }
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
            | Act::CalendarEvent { .. }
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

/// Each lieer account whose Connect card for a sign-in with Google was tapped.
fn moving<'a>(
    declared: &'a Declared,
    inbox: &'a inbox::Fold,
) -> impl Iterator<Item = Connection> + 'a {
    let held = declared.connections();
    let mut asked: Vec<Connection> = inbox
        .objects()
        .filter(|object| {
            object.reading.shown().is_some_and(|answer| {
                matches!(answer.response, Responded::Done(Done::Acted { .. }))
            })
        })
        .filter_map(move |object| {
            let Proposal::Act(Act::Connect { connection }) = &object.asked.proposal else {
                return None;
            };
            held.get(&connection.key())
                .is_some_and(|account| connection.moves(account))
                .then(|| connection.clone())
        })
        .collect();
    asked.sort();
    asked.dedup();
    asked.into_iter()
}

/// The removal of every pasted link of an account that reads its calendars with Google.
fn read_through<'a>(
    declared: &'a Declared,
    secrets: &'a dyn Secrets,
    inbox: &'a inbox::Fold,
) -> impl Iterator<Item = Owed> + 'a {
    inbox
        .objects()
        .filter(|object| object.asked.proposer == Proposer::Box)
        .filter_map(move |object| {
            let Proposal::Act(Act::Connect { connection }) = &object.asked.proposal else {
                return None;
            };
            let Params::Address(account) = connection.params() else {
                return None;
            };
            let (link, card) = pasted(declared, inbox, &object.asked.reasons)?;
            reads_calendars(declared, secrets, account).then(|| retiring(link, card))
        })
}

/// Whether the box reads `account`'s calendars through a Google grant that holds them.
fn reads_calendars(declared: &Declared, secrets: &dyn Secrets, account: &EmailAddress) -> bool {
    let held = secrets.google_grant(account);
    declared.accounts.iter().any(|declared| {
        declared.email.as_str() == account.as_str()
            && Provider::held(&declared.sync, &held, false).contains(&Provider::Google)
    }) && matches!(held, Held::Signed(parts) if parts.contains(Scope::Calendar))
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
fn card(
    step: Step,
    (declared, google): (&Declared, Google<'_>),
    inbox: &inbox::Fold,
) -> Option<Owed> {
    match step {
        Step::Consent { slot, account } => Some(signing_in(
            inbox,
            Act::Consent {
                slot,
                account: account.clone(),
            },
            &account,
            slot.why_asked(&account),
        )),
        Step::AuthCode { account } => Some(signing_in(
            inbox,
            Act::GoogleSignIn {
                account: account.clone(),
                scopes: Scopes::all(),
            },
            &account,
            format!(
                "{account} is connected and holds no sign-in with Google to read its mail \
                 and calendars"
            ),
        )),
        Step::GoogleClient => google.redirect.map(|redirect| {
            Owed::one(
                Proposal::Act(Act::GoogleClient {
                    redirect: redirect.clone(),
                }),
                "A Google account is connected, and every Google account signs in through a \
                 Google Cloud client of your own, which the box does not hold yet.",
            )
        }),
        Step::Grant { account } => {
            let (grant, _) = code_grant(declared, &account)?;
            Some(signing_in(
                inbox,
                Act::AuthCode {
                    grant: grant.name().to_string(),
                    account: account.clone(),
                },
                &account,
                format!("{account} is connected and its sign-in to its provider is not kept yet"),
            ))
        }
        // The client's two secrets are settable names, so the secret rule asks for each.
        Step::Secret { .. } | Step::Client { .. } | Step::SignIn | Step::Terminal { .. } => None,
    }
}

/// The authorization-code grant the table of the account `email` declares.
pub(super) fn code_grant<'a>(
    declared: &'a Declared,
    email: &EmailAddress,
) -> Option<(
    &'a suzatary_services::plugin::Grant,
    &'a suzatary_grant::AuthCode,
)> {
    let held = declared
        .accounts
        .iter()
        .find(|held| held.email.as_str() == email.as_str())?;
    let Sync::Plugin(by) = &held.sync else {
        return None;
    };
    (declared.plugins.iter())
        .find(|manifest| manifest.name().as_str() == by.plugin)?
        .allowed()
        .auth_code_grant()
}

/// Each Google account whose grant lacks a part its connection reads: a sign-in card for it.
fn lacking<'a>(
    declared: &'a Declared,
    secrets: &'a dyn Secrets,
    inbox: &'a inbox::Fold,
) -> impl Iterator<Item = Owed> + 'a {
    declared
        .accounts
        .iter()
        .filter(|account| matches!(account.sync, Sync::Google))
        .map(|account| account.email.address())
        .filter_map(move |account| match secrets.google_grant(account) {
            Held::Signed(parts) => Scopes::all().missing(&parts).map(|missing| {
                let why = format!(
                    "{account} is signed in with Google without {}, which it was not granted: \
                     this asks Google for {} alone",
                    missing.sentence(),
                    if missing.iter().count() == 1 {
                        "it"
                    } else {
                        "them"
                    }
                );
                signing_in(
                    inbox,
                    Act::GoogleSignIn {
                        account: account.clone(),
                        scopes: missing,
                    },
                    account,
                    why,
                )
            }),
            Held::NotSignedIn => None,
        })
}

fn signing_in(inbox: &inbox::Fold, act: Act, account: &EmailAddress, why: String) -> Owed {
    let owed = Owed::one(Proposal::Act(act), why);
    match connected(inbox, account) {
        Some(at) => owed.since(at),
        None => owed,
    }
}

/// When `account` was last connected from a card.
fn connected(inbox: &inbox::Fold, account: &EmailAddress) -> Option<Datetime> {
    inbox
        .objects()
        .filter(|object| match &object.asked.proposal {
            Proposal::Act(Act::Connect { connection }) => {
                connection.key().group == Group::Mail
                    && connection.key().name.eq_ignore_ascii_case(account.as_str())
            }
            _ => false,
        })
        .filter_map(|object| match object.reading.shown() {
            Some(answer) if matches!(answer.response, Responded::Done(Done::Acted { .. })) => {
                Some(answer.at)
            }
            _ => None,
        })
        .max()
}

fn outside(declared: &Declared, plugin: &PluginName, origin: &Origin) -> bool {
    declared
        .plugins
        .iter()
        .any(|manifest| manifest.name() == plugin && !manifest.allows(origin))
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
        connection.called()
    )
}

pub type Filer<'a> = (
    Conversations<'a>,
    &'a dyn Prodrome<InboxEvent>,
    &'a dyn Clock,
);

/// File the box's card asking to let `plugin`, a bundle of `release`, reach `origin`.
pub fn grant(
    to: Filer<'_>,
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
        ),
    )
}

/// File the box's card asking to connect `connection`, a Google account whose calendar was pasted.
pub fn connect(to: Filer<'_>, connection: Connection, pasted: &ProposalRef) -> Result<(), Refusal> {
    let why = connecting(&connection);
    tapped(
        to,
        Owed::one(Proposal::Act(Act::Connect { connection }), why).about(&[pasted.clone().into()]),
    )
}

/// File the box's card asking to remove `link`, pasted for an account signed in with Google.
pub fn retire(to: Filer<'_>, link: Connection, pasted: &ProposalRef) -> Result<(), Refusal> {
    tapped(to, retiring(link, pasted.clone()))
}

/// File `owed`, a card a tap asked for; the next filing holds it while [`unmet`] owes it.
fn tapped((conversations, inbox, clock): Filer<'_>, owed: Owed) -> Result<(), Refusal> {
    let now = clock.now();
    // Each paste is the owner asking again, so a grant once dismissed is asked for anew; a
    // connection is its content alone, so one dismissed stays dismissed.
    let owed = owed.since(now).holding();
    owed.file(conversations, inbox, now).map(|_| ())
}
