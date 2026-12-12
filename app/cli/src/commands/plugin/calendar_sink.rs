//! A tapped calendar event, inserted through the sink table of the account's calendar.
//!
//! The sink renders the event's object into the provider's request and the host performs it once
//! over the `Dir` ledger. A 2xx only says the provider took the request, so the card ends "sent":
//! the box reads the calendar back after the account's next sync (`calendar_read_back`).

use suzatary_base::capability::Clock as _;
use suzatary_base::effect_name::EffectName;
use suzatary_google::calendar::{NewEvent, Provider};
use suzatary_health::health::plugin::{PluginName, Refusal};
use suzatary_inbox::secretary::responded::{Done, Performed, Tried};
use suzatary_io_local::clock::SystemClock;
use suzatary_io_sources::notify::Sinks as _;
use suzatary_mail::mail::account::MailAccount;
use suzatary_plugin::{Dir, Object, Performed as Sent};
use suzatary_services::plugin::Manifest;

use super::mailboxes::Deployed;

/// How the performance of one insert came out.
#[derive(Debug, PartialEq, Eq)]
enum Insert {
    /// The provider took the request: the calendar is read to confirm it.
    Sent,
    /// The provider already held the event under this key.
    Held,
    /// An earlier performance claimed this very object.
    Already,
    NotSent(String),
}

/// What `answers`, the statuses of an insert's one request, say. Google answers `409` to an `id`
/// its calendar holds; no other provider's status means that.
fn judged(provider: Provider, answers: &[Result<u16, Refusal>]) -> Insert {
    match (provider, answers) {
        (_, [Ok(200..=299)]) => Insert::Sent,
        (Provider::Google, [Ok(409)]) => Insert::Held,
        _ => Insert::NotSent(
            (answers.iter())
                .map(|answer| match answer {
                    Ok(status) => format!("the calendar answered {status}"),
                    Err(refusal) => format!(
                        "{refusal}; the event may have been added, and a tap again names the \
                         same event, so the calendar holds it once"
                    ),
                })
                .collect::<Vec<_>>()
                .join(", "),
        ),
    }
}

/// One insert of `event` through the sink table `table`: what its request came to.
fn insert(
    sinks: &Deployed,
    ledger: &Dir,
    provider: Provider,
    table: &PluginName,
    (event, effect): (&NewEvent, &EffectName),
) -> Insert {
    let name = table.as_str();
    let (sink, effects) = match sinks.load(name) {
        Ok(loaded) => loaded,
        Err(why) => return Insert::NotSent(format!("the {name} sink: {why}")),
    };
    let object = Object::new(event.object(effect, SystemClock.now()));
    let prepared = match sink.prepare(&effects, &object) {
        Ok(prepared) => prepared,
        Err(unperformed) => return Insert::NotSent(format!("{name}: {unperformed}")),
    };
    match prepared.perform(&effects, ledger) {
        Err(unwritten) => Insert::NotSent(unwritten.to_string()),
        Ok(Sent::Already) => Insert::Already,
        Ok(Sent::Unsigned(refusal)) => Insert::NotSent(format!("{name}: {refusal}")),
        Ok(Sent::Sent(answers)) => judged(provider, &answers),
    }
}

/// The tapped `event`, inserted into the calendar of `account` at `provider` through the account's
/// sink table, and what that comes to for the card.
pub(crate) fn tapped(
    (sinks, ledger): (&Deployed, &Dir),
    (account, provider): (&MailAccount, Provider),
    tables: &[Manifest],
    (event, effect): (&NewEvent, &EffectName),
) -> Performed {
    let not_sent = |reason: String| Performed::Tried(Tried::NotSent { reason });
    let Some(table) = provider.insert_table(&account.sync, tables) else {
        return not_sent(format!(
            "no [[plugins]] table of the {} bundle inserts into {}'s calendar: declare one that \
             names the grant of the account's calendar table",
            provider.insert_bundle(),
            account.email
        ));
    };
    let insert = insert(sinks, ledger, provider, table.name(), (event, effect));
    match &insert {
        Insert::Sent | Insert::Held => sinks.delivered(table.name(), Ok(())),
        Insert::NotSent(why) => sinks.delivered(table.name(), Err(why.as_str())),
        Insert::Already => {}
    }
    let (account, sentence) = (account.email.address(), event.sentence());
    match insert {
        Insert::Sent => Done::Acted {
            what: format!(
                "added {sentence} to {account}'s calendar as event {effect}; the box reads the \
                 calendar to confirm it"
            ),
        }
        .into(),
        Insert::Held => Done::Acted {
            what: format!(
                "{account}'s calendar already holds {sentence} as event {effect}; nothing was \
                 added again"
            ),
        }
        .into(),
        Insert::Already => Done::Acted {
            what: format!(
                "{sentence} was sent to {account}'s calendar as event {effect} before; the box \
                 reads the calendar to confirm it"
            ),
        }
        .into(),
        Insert::NotSent(reason) => not_sent(reason),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Only Google's `409` says its calendar holds the event; a Graph `409`, a refusal and a
    /// status past 2xx are not sent.
    #[test]
    fn a_status_is_sent_held_or_not_sent_by_its_provider() {
        let status = |provider, code| judged(provider, &[Ok(code)]);
        assert_eq!(status(Provider::Google, 200), Insert::Sent);
        assert_eq!(status(Provider::Microsoft, 201), Insert::Sent);
        assert_eq!(status(Provider::Google, 409), Insert::Held);
        for (provider, code) in [
            (Provider::Microsoft, 409),
            (Provider::Google, 403),
            (Provider::Microsoft, 500),
        ] {
            assert!(
                matches!(status(provider, code), Insert::NotSent(_)),
                "{provider:?} {code}"
            );
        }
        assert!(matches!(judged(Provider::Google, &[]), Insert::NotSent(_)));
    }
}
