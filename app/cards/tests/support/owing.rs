//! The noticed sets the rule's laws build, here and in core's integration tests: test support,
//! never production.

use super::{Noticed, Owed};
use suzatary_base::capability::Datetime;
use suzatary_base::conversation_id::ConversationId;
use suzatary_base::reference::ProposalRef;
use suzatary_connect::settings::{MODEL_TOKEN, Settables};
use suzatary_inbox::secretary::acts::Act;
use suzatary_inbox::secretary::inbox::{self, Asked, Price, ProposalId};
use suzatary_inbox::secretary::inbox_event::InboxEvent;
use suzatary_inbox::secretary::proposal::{Proposal, Reasons};
use suzatary_inbox::secretary::proposer::Proposer;
use suzatary_store::store::Prodrome;

/// The two secrets the `fcm` table declares.
pub const FCM: [&str; 2] = ["PLUGIN_FCM_GOOGLE", "PLUGIN_FCM_SPARE"];

/// The settables of a deployment whose `fcm` table declares `names`.
#[must_use]
pub fn fcm(names: &[&str]) -> Settables {
    let table = suzatary_services::plugin::Manifest::of_nothing("fcm", names);
    Settables::derive(MODEL_TOKEN, None, &[table])
}

/// Files `proposal` as the card `index` of `conversation`, its reasons naming `source`.
pub fn filed(
    inbox: &impl Prodrome<InboxEvent>,
    proposer: Proposer,
    (conversation, index): (&str, usize),
    proposal: Proposal,
    source: &str,
    at: Datetime,
) -> ProposalId {
    let asked = Asked {
        proposer,
        proposal,
        reasons: Reasons::new("asked", vec![source.parse().expect("a reference")])
            .expect("reasons"),
        asked: ProposalRef {
            conversation: ConversationId::new(conversation).expect("a slug"),
            index,
        },
        price: Price::unpriced(),
    };
    inbox::ask(
        inbox,
        asked,
        &suzatary_lines::secretary::transcript::writer(),
        at,
    )
    .expect("filed")
}

/// The acts the box asks for and nobody has answered.
#[must_use]
pub fn open(inbox: &impl Prodrome<InboxEvent>) -> Vec<Act> {
    inbox::fold(inbox)
        .expect("reads")
        .objects()
        .filter(|object| object.asked.proposer == Proposer::Box && object.reading.open())
        .filter_map(|object| match &object.asked.proposal {
            Proposal::Act(act) => Some(act.clone()),
            _ => None,
        })
        .collect()
}

/// The instant `minute` minutes into a fixed hour.
#[must_use]
pub fn at(minute: u32) -> Datetime {
    Datetime::new(2026, 10, 7, 9, minute, 0, 0).expect("an instant")
}

#[must_use]
pub fn secret(name: &str) -> Proposal {
    Proposal::Act(Act::Secret {
        name: name.to_owned(),
        why: format!("{name} is declared"),
    })
}

#[must_use]
pub fn owed(names: &[&str]) -> Owed {
    names
        .iter()
        .map(|name| Noticed {
            proposal: secret(name),
            why: format!("{name} is owed"),
            since: None,
            about: Vec::new(),
            again: false,
        })
        .collect()
}

/// A store that answers `Missing` for everything but the names in `locked`, `failed` and
/// `set`.
#[derive(Default)]
pub struct Store {
    pub locked: Vec<&'static str>,
    pub failed: Vec<&'static str>,
    pub set: Vec<String>,
    pub asked: std::sync::atomic::AtomicUsize,
}

impl suzatary_connect::secrets::Secrets for Store {
    fn secret_state(
        &self,
        settable: &suzatary_connect::settings::Settable,
    ) -> suzatary_connect::secrets::SecretState {
        self.asked.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        if self.locked.contains(&settable.name()) {
            suzatary_connect::secrets::SecretState::Locked
        } else if self.failed.contains(&settable.name()) {
            suzatary_connect::secrets::SecretState::Failed
        } else if self.set.iter().any(|name| name == settable.name()) {
            suzatary_connect::secrets::SecretState::Set
        } else {
            suzatary_connect::secrets::SecretState::Missing
        }
    }

    fn mail_grants(
        &self,
        _account: &suzatary_mail::mail::account::MailAccount,
    ) -> suzatary_connect::secrets::MailGrants {
        suzatary_connect::secrets::MailGrants::default()
    }
}
