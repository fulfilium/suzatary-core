//! A source that has stalled (an account whose sync failed, or a device that holds answers it
//! could not hand over, each past its class's bound) proposes a todo on the upkeep chain, which a
//! tap performs; the act is a function of the source and the instant it last succeeded, so asking
//! again asks for the same object, and a new failure after a success is a new act.

use crate::secretary::{Bound, WRITES_AS};
use prodrome_data::sign::PublicKey;
use std::collections::BTreeSet;
use suzatary_base::conversation_id::ConversationId;
use suzatary_base::escape::escape_markup;
use suzatary_base::reference::Reference;
use suzatary_base::refusal::Refusal;
use suzatary_base::zone::Zone;
use suzatary_connect::deployment::Deployment;
use suzatary_health::health::SourceKey;
use suzatary_health::health::{Instant, Reading};
use suzatary_inbox::secretary::changes;
use suzatary_inbox::secretary::changes::{Act, Changeset};
use suzatary_inbox::secretary::inbox;
use suzatary_inbox::secretary::inbox_reading::Reading as InboxReading;
use suzatary_inbox::secretary::proposal::{Proposal, Reasons};
use suzatary_inbox::secretary::responded::Withdrawal;
use suzatary_record::todo::TodoFields;
use suzatary_signatures::believed::ChainSides as _;

/// What every todo of [`Subject::todo`] begins with, one prefix for each kind of source.
const MAIL: &str = "mailsync";
const DEVICE: &str = "devicereport";

/// What a stalled source names: the account whose sync failed, or the device that holds answers.
enum Subject<'a> {
    Mail(&'a str),
    Device(&'a PublicKey),
}

impl<'a> Subject<'a> {
    fn of(source: &'a SourceKey) -> Option<Self> {
        match source {
            SourceKey::Mail(account) => Some(Self::Mail(account.as_str())),
            SourceKey::Device(key) => Some(Self::Device(key)),
            SourceKey::Plugin(_) | SourceKey::Link { .. } | SourceKey::Drive => None,
        }
    }

    fn prefix(&self) -> &'static str {
        match self {
            Self::Mail(_) => MAIL,
            Self::Device(_) => DEVICE,
        }
    }

    fn name(&self) -> String {
        match self {
            Self::Mail(account) => account.to_lowercase(),
            Self::Device(key) => key.as_str().to_owned(),
        }
    }

    /// The todo its failure since `since` proposes: its prefix and a digest of the two, since a
    /// todo id is letters and digits and an address is not.
    fn todo(&self, since: Instant) -> String {
        use sha2::Digest as _;
        let digest = sha2::Sha256::digest(format!(
            "{}\n{}",
            self.name(),
            since.format("%Y-%m-%dT%H:%M:%S")
        ));
        format!("{}{}", self.prefix(), &hex::encode(digest)[..12])
    }
}

/// An instant as the owner reads it, the owner's zone named: `2026-10-01 05:00 America/New_York`.
fn on_the_owners_clock(zone: Zone, at: Instant) -> String {
    format!(
        "{} {}",
        suzatary_base::day::instant_text(zone.wall(at)),
        zone.name()
    )
}

/// The act a source's failure since `since` proposes: its text is the box's own and the name is
/// escaped as data. A mail sync's words stay out of it; a device's report words are the box's
/// own (a build, a class, a store and the core's error), and hold nothing a person wrote.
fn act_of(zone: Zone, subject: &Subject<'_>, since: Instant, words: &str) -> Act {
    let (body, detail) = match subject {
        Subject::Mail(account) => (
            format!("Restore the mail sync of {account}"),
            format!(
                "It has not synced since {}; the Settings page shows what its sync says now.",
                on_the_owners_clock(zone, since)
            ),
        ),
        Subject::Device(key) => (
            format!(
                "Find why device {} holds answers it could not hand over",
                &key.as_str()[..8]
            ),
            format!(
                "Device {} has held them since {}; it says: {words}",
                key.as_str(),
                on_the_owners_clock(zone, since)
            ),
        ),
    };
    Act::Add {
        todo: subject.todo(since),
        fields: TodoFields {
            body: escape_markup(&body).as_str().to_owned(),
            rationale: String::new(),
            kind: "todo".to_owned(),
            category: String::new(),
            price: None,
            detail: escape_markup(&detail).as_str().to_owned(),
            waiting_on: String::new(),
        },
        from: changes::Provenance::default(),
    }
}

/// Propose the todo for every account whose sync has stalled at `now`, on the upkeep chain,
/// in `conversation`; answers each proposal's index. A deployment with no `[upkeep]` proposes
/// nothing, and neither does an account whose todo the chain already holds.
pub fn propose_persistent(
    chains: &[Bound<'_>],
    deployment: &Deployment,
    conversation: &ConversationId,
) -> Result<Vec<usize>, Refusal> {
    let Some(bound) = super::upkeep(chains, deployment)? else {
        return Ok(Vec::new());
    };
    let zone = deployment.zone;
    let caps = &bound.caps;
    let now = prodrome_data::instant::instant_of(caps.clock.now());
    let healths = caps
        .health
        .healths()
        .map_err(|failed| Refusal::internal(format!("the sources' health register: {failed}")))?;
    let sides = caps.chain.sides()?;
    let nodes = &sides.0;
    let held = suzatary_todo::view::events_of(nodes);
    let mut proposed = Vec::new();
    let mut stalled = BTreeSet::new();
    for (source, reading) in healths.readings() {
        let (Some(subject), Reading::Failing { words, since, .. }) =
            (Subject::of(source), &reading)
        else {
            continue;
        };
        if reading.stalled_since(now).is_none() {
            continue;
        }
        let todo = subject.todo(*since);
        stalled.insert(todo.clone());
        if held.iter().any(|event| event.todo().as_str() == todo) {
            continue;
        }
        let changeset = Changeset::new(bound.name, vec![act_of(zone, &subject, *since, words)])
            .map_err(|failed| Refusal::internal(failed.to_string()))?;
        let preview = suzatary_signatures::believed::Preview::of(caps.chain.objects()?)
            .map_err(|failed| Refusal::internal(failed.to_string()))?;
        changes::events_of(
            &changeset,
            &preview,
            &changes::Building {
                now: suzatary_base::zone::Moment {
                    at: caps.clock.now(),
                    zone,
                },
                by: WRITES_AS,
                untrusted: &bound.policy.untrusted,
                typeset: caps.render,
            },
        )?;
        let reasons = Reasons::new(
            format!(
                "{} has stalled since {}, and says: {words}",
                subject.name(),
                on_the_owners_clock(zone, *since)
            ),
            vec![Reference::Briefing {
                date: zone.day(now),
            }],
        )
        .map_err(|failed| Refusal::internal(failed.to_string()))?;
        proposed.push(super::verbs::propose(
            caps,
            &[],
            conversation,
            Proposal::Changes(changeset),
            &reasons,
            None,
            None,
        )?);
    }
    withdraw_ended(caps, &stalled, zone, now)?;
    Ok(proposed)
}

/// Withdraw each unanswered card for a todo that `stalled` no longer names: its account syncs
/// again, or has begun a new failure.
fn withdraw_ended(
    caps: &crate::secretary::Secretary<'_>,
    stalled: &BTreeSet<String>,
    zone: Zone,
    now: Instant,
) -> Result<(), Refusal> {
    let inbox = inbox::fold(caps.inbox)?;
    for object in inbox.objects() {
        let Proposal::Changes(changeset) = &object.asked.proposal else {
            continue;
        };
        let [Act::Add { todo, .. }] = changeset.acts() else {
            continue;
        };
        if !matches!(object.reading, InboxReading::Standing)
            || ![MAIL, DEVICE].iter().any(|prefix| todo.starts_with(prefix))
            || stalled.contains(todo)
        {
            continue;
        }
        let why = Withdrawal::NoLongerNeeded {
            why: format!(
                "The mail sync no longer fails as it did; checked {}.",
                on_the_owners_clock(zone, now)
            ),
        };
        inbox::withdraw(
            caps.inbox,
            &object.id,
            &suzatary_lines::secretary::transcript::writer(),
            caps.clock.now(),
            why,
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A register holding one account that last synced `minutes` before the clock and has failed
    /// ever since.
    struct FailingFor(i64);

    impl suzatary_health::health::Register<SourceKey> for FailingFor {
        fn healths(
            &self,
        ) -> Result<suzatary_health::health::Healths<SourceKey>, suzatary_store::store::StoreError>
        {
            use suzatary_base::capability::Clock as _;
            let now = prodrome_data::instant::instant_of(suzatary_base::capability::Nothing.now());
            let row = |ok| suzatary_mail::mail::sync_report::SyncReport {
                unheld: None,
                synced: vec![suzatary_mail::mail::sync_report::AccountSync {
                    account: suzatary_mail::mail::account_email::AccountEmail::new(
                        "ada@hotmail.test",
                    )
                    .expect("an address"),
                    outcome: ok,
                    tail: "IMAP: not connected".to_owned(),
                }],
                notmuch: String::new(),
            };
            let at = |minutes| now - chrono::Duration::minutes(minutes);
            let failed = suzatary_mail::outcome::Outcome::Failed(
                suzatary_mail::mail::fault::Fault::Unclassified,
            );
            let healths = suzatary_health::health::Healths::of_sync;
            Ok(
                healths(&row(suzatary_mail::outcome::Outcome::Succeeded), at(self.0))
                    .join(&healths(&row(failed), at(0))),
            )
        }
    }

    /// A register whose account failed 90 minutes ago and has synced since.
    struct SyncsAgain;

    impl suzatary_health::health::Register<SourceKey> for SyncsAgain {
        fn healths(
            &self,
        ) -> Result<suzatary_health::health::Healths<SourceKey>, suzatary_store::store::StoreError>
        {
            use suzatary_base::capability::Clock as _;
            let now = prodrome_data::instant::instant_of(suzatary_base::capability::Nothing.now());
            let synced = suzatary_mail::outcome::Outcome::Succeeded;
            let report = suzatary_mail::mail::sync_report::SyncReport {
                unheld: None,
                synced: vec![suzatary_mail::mail::sync_report::AccountSync {
                    account: suzatary_mail::mail::account_email::AccountEmail::new(
                        "ada@hotmail.test",
                    )
                    .expect("an address"),
                    outcome: synced,
                    tail: String::new(),
                }],
                notmuch: String::new(),
            };
            Ok(FailingFor(90)
                .healths()?
                .join(&suzatary_health::health::Healths::of_sync(&report, now)))
        }
    }

    /// What the rule proposes over two bound chains, `life` and `ops`, when `[upkeep]` names
    /// `upkeep`, and the chain each card in the inbox then writes to.
    fn proposed(
        health: &dyn suzatary_health::health::Register<SourceKey>,
        stores: &Stores,
        upkeep: Option<&str>,
    ) -> (Vec<usize>, Vec<String>) {
        use suzatary_base::chains::ChainName;
        use suzatary_testkit::world::deployment;
        let policy = |name: &str| deployment::chain(name, prodrome_data::policy::Untrusted::of([]));
        let (life, ops) = (policy("life"), policy("ops"));
        let deployment = Deployment {
            upkeep: upkeep.map(|name| ChainName::new(name).expect("a slug")),
            ..deployment::of(vec![life.clone(), ops.clone()])
        };
        let caps = crate::secretary::Secretary {
            health,
            conversations: stores.lines.conversations(),
            inbox: &stores.inbox,
            ..crate::secretary::Secretary::nothing()
        };
        let chains = [&life, &ops].map(|policy| Bound {
            name: policy.name.as_str(),
            caps,
            policy,
        });
        let indices = propose_persistent(&chains, &deployment, &stores.id).expect("an answer");
        let inbox = suzatary_inbox::secretary::inbox::fold(&stores.inbox).expect("reads");
        let written = inbox.objects().map(|object| match &object.asked.proposal {
            Proposal::Changes(changeset) => changeset.chain().to_owned(),
            other => panic!("the rule proposes chain acts, not {other:?}"),
        });
        (indices, written.collect())
    }

    struct Stores {
        lines: suzatary_stores::stores::conversations::InMemory,
        inbox:
            suzatary_stores::stores::InMemory<suzatary_inbox::secretary::inbox_event::InboxEvent>,
        id: ConversationId,
    }

    fn stores() -> Stores {
        let stores = Stores {
            lines: suzatary_stores::stores::conversations::InMemory::default(),
            inbox: suzatary_stores::stores::InMemory::default(),
            id: ConversationId::new("default").expect("a slug"),
        };
        suzatary_lines::secretary::transcript::start(
            stores.lines.conversations(),
            &stores.id,
            &suzatary_conversations::secretary::store::Entry::Opened {
                at: suzatary_base::capability::Datetime::new(2026, 10, 1, 8, 0, 0, 0)
                    .expect("an instant"),
                title: suzatary_memory::secretary::words::Words::kept("Default".to_owned()),
                model: "a fake model".to_owned(),
                kind: suzatary_conversations::secretary::store::Kind::Topic,
            },
        )
        .expect("opens");
        stores
    }

    /// An hour's failure proposes one todo on the upkeep chain alone, whatever it is called (the
    /// routing boundary), and asking again asks for the same one; a younger failure, or no
    /// `[upkeep]`, proposes nothing.
    #[test]
    fn a_failure_past_an_hour_is_proposed_once_on_the_upkeep_chain() {
        for upkeep in ["ops", "life"] {
            let (held, once) = (stores(), (vec![0], vec![upkeep.to_owned()]));
            assert_eq!(proposed(&FailingFor(90), &held, Some(upkeep)), once);
            assert_eq!(
                proposed(&FailingFor(90), &held, Some(upkeep)),
                once,
                "the same object"
            );
        }
        let nothing = (Vec::new(), Vec::new());
        assert_eq!(proposed(&FailingFor(30), &stores(), Some("ops")), nothing);
        assert_eq!(proposed(&FailingFor(90), &stores(), None), nothing);
    }

    /// A card stands while its account fails and is withdrawn at the next briefing once the account
    /// syncs again; a card whose account still fails stays.
    #[test]
    fn a_card_is_withdrawn_once_its_account_syncs_again() {
        let standing = |stores: &Stores| {
            suzatary_inbox::secretary::inbox::fold(&stores.inbox)
                .expect("reads")
                .objects()
                .filter(|object| {
                    matches!(
                        object.reading,
                        suzatary_inbox::secretary::inbox_reading::Reading::Standing
                    )
                })
                .count()
        };
        let (failing, recovered) = (stores(), stores());
        proposed(&FailingFor(90), &failing, Some("ops"));
        proposed(&FailingFor(90), &recovered, Some("ops"));
        assert_eq!(standing(&failing), 1);
        proposed(&FailingFor(90), &failing, Some("ops"));
        assert_eq!(standing(&failing), 1, "still failing keeps it");
        proposed(&SyncsAgain, &recovered, Some("ops"));
        assert_eq!(standing(&recovered), 0, "synced again withdraws it");
    }
}
