//! The read-back of the calendar events a tap sent: after a sync of an account's calendar, each
//! card sent into the span the read lists is judged against what the store holds, and one the
//! calendar does not hold has an open todo on the upkeep chain that names the card.

use std::collections::BTreeMap;
use suzatary_inbox::secretary::calendar_insert::CalendarInsert;

use chrono::NaiveDateTime;
use prodrome_data::instant::instant_of;
use suzatary_base::reference::ProposalRef;
use suzatary_google::calendar::{self, Provider, ReadBack};
use suzatary_inbox::secretary::acts::Act;
use suzatary_inbox::secretary::inbox::{self, ProposalId};
use suzatary_inbox::secretary::inbox_reading::Reading;
use suzatary_inbox::secretary::proposal::Proposal;
use suzatary_inbox::secretary::responded::{Done, Responded};
use suzatary_mail::mail::account::MailAccount;
use suzatary_mail::mail::account_email::AccountEmail;
use suzatary_secretary::secretary::conditions::{self, Verdict};
use suzatary_secretary::secretary::keep::{Due, Evidence, OnClosed};
use suzatary_services::plugin::Manifest;

use crate::instance::Instance;

/// A performed calendar card, as the read-back judges it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Card {
    asked: ProposalRef,
    id: ProposalId,
    sent: calendar::Sent,
    /// The account whose calendar was written.
    whose: String,
}

/// The cards of `provider`'s calendar of `account` that a tap sent at or after `since`, which
/// ended "sent" and not in a refusal: a card a later tap settled another way is not read back.
fn performed(
    fold: &inbox::Fold,
    (account, provider): (&MailAccount, Provider),
    since: NaiveDateTime,
) -> Vec<Card> {
    fold.objects()
        .filter_map(|object| {
            let Proposal::Act(Act::CalendarEvent(CalendarInsert {
                account: tapped,
                provider: at,
                event,
            })) = &object.asked.proposal
            else {
                return None;
            };
            let Reading::One(answer) = &object.reading else {
                return None;
            };
            let sent_at = instant_of(answer.at);
            (account.email.is(tapped.as_str())
                && *at == provider
                && matches!(answer.response, Responded::Done(Done::Acted { .. }))
                && sent_at >= since)
                .then(|| Card {
                    asked: object.asked.asked.clone(),
                    id: object.id.clone(),
                    sent: calendar::Sent {
                        event: object.id.effect(),
                        when: event.when,
                        at: sent_at,
                    },
                    whose: tapped.to_string(),
                })
        })
        .collect()
}

/// The row of each card `read` judges, under an id of the card: broken while the calendar does
/// not hold its event, and unread while the read cannot say.
fn judged(cards: &[Card], read: calendar::Read<'_>) -> BTreeMap<String, Verdict<Evidence>> {
    cards
        .iter()
        .map(|card| {
            let verdict = match card.sent.read_back(read) {
                ReadBack::Found(_) => Verdict::Holds,
                ReadBack::Missing => Verdict::Broken(evidence(card)),
                ReadBack::Waiting | ReadBack::Unlisted => Verdict::Unread,
            };
            (format!("calendarmissing{}", card.id), verdict)
        })
        .collect()
}

/// What a card's row says, due on the day of its event.
fn evidence(card: &Card) -> Evidence {
    let day = match card.sent.when {
        calendar::When::Timed { start, .. } => start.date(),
        calendar::When::AllDay { start, .. } => start,
    };
    Evidence::plain(
        &format!("Check that the calendar holds the event of {}", card.asked),
        &format!(
            "The card {} added event {} to the calendar of {}, and a read of that calendar ten \
             minutes or more later does not list it. A tap on the card again sends it again under \
             the same name, so the calendar holds it once.",
            card.asked, card.sent.event, card.whose
        ),
        Some(Due {
            day,
            why: "The event is on this day.".to_owned(),
        }),
    )
}

/// Whether `table` is the one that reads `account`'s calendar: the one on its mail's grant, or
/// else the one signed in for its address.
fn reads_of(
    provider: Provider,
    table: &Manifest,
    account: &MailAccount,
    tables: &[Manifest],
) -> bool {
    match provider.calendar_table(&account.sync, tables) {
        Some(reader) => reader.name() == table.name(),
        None => table.account() == Some(&AccountEmail::folded(account.email.address())),
    }
}

/// After a sync of the calendar table `table` whose read began at `began` and was stored: judge
/// each calendar card a tap sent into the span the read lists, and keep the upkeep chain's row of
/// each true to it. The lines say what could not be done.
pub(crate) fn read_back(
    instance: &Instance,
    table: &Manifest,
    began: NaiveDateTime,
) -> Vec<String> {
    let Some(provider) = Provider::reading(table) else {
        return Vec::new();
    };
    let accounts: Vec<&MailAccount> = (instance.mail.accounts.accounts().iter())
        .filter(|account| reads_of(provider, table, account, &instance.plugins.manifests))
        .collect();
    if accounts.is_empty() {
        return Vec::new();
    }
    let said = |why: String| vec![format!("calendar {}: {why}", table.name())];
    let held = match suzatary_io_chains::calendar::held(instance.plugins.store(table.name())) {
        Ok(held) => held,
        Err(failed) => return said(format!("its store was not read back: {failed}")),
    };
    let fold = match inbox::fold(&instance.inbox_store()) {
        Ok(fold) => fold,
        Err(refused) => {
            return said(format!(
                "the inbox was not read back: {}",
                refused.message()
            ));
        }
    };
    let (from, to) = calendar::window(began);
    let read = calendar::Read {
        began,
        from,
        to,
        held: &held,
    };
    let cards: Vec<Card> = accounts
        .into_iter()
        .flat_map(|account| performed(&fold, (account, provider), from))
        .collect();
    let reading = conditions::Reading {
        read: "A read of the calendar lists the event.".to_owned(),
        said: judged(&cards, read),
        cleared: Vec::new(),
    };
    // A person may have deleted the event on purpose, so a closed row is their answer.
    match crate::commands::secretary::keep(instance, &reading, OnClosed::Stays) {
        Ok(()) => Vec::new(),
        Err(unkept) => said(format!("its missing events were not filed: {unkept}")),
    }
}

#[cfg(test)]
mod tests {
    use suzatary_mail::mail::account::{ByPlugin, Sync};
    use suzatary_mail::mail::folders::Folders;

    use super::*;

    fn table(name: &str, more: &str) -> Manifest {
        let upper = name.to_uppercase();
        let text = format!(
            r#"
            name = "{name}"
            from = "data:plugins/{name}"
            component = "sha256:0000000000000000000000000000000000000000000000000000000000000000"
            schema = "sha256:1111111111111111111111111111111111111111111111111111111111111111"
            origins = ["https://www.googleapis.com"]
            {more}
            [[grants]]
            name = "PLUGIN_{upper}_ACCOUNT"
            purpose = ["read"]
            parts = ["calendar"]
            origin = "https://www.googleapis.com"
            paths = ["/calendar/v3/"]
            [grants.flow]
            kind = "auth-code"
            authorize = "https://auth.example.test/authorize"
            token = "https://auth.example.test/token"
            client-id = "PLUGIN_{upper}_CLIENT_ID"
            client-secret = "PLUGIN_{upper}_CLIENT_SECRET"
            parts = [{{ name = "calendar", sentence = "its calendar", scopes = ["calendar"] }}]
            "#
        );
        Manifest::from_table(toml::from_str(&text).expect("toml")).expect("a manifest")
    }

    /// A calendar signed in on its own, on no grant of its mail's, is read back for the account of
    /// its address, and for no other.
    #[test]
    fn a_calendar_signed_in_alone_reads_its_own_account_back() {
        let account = MailAccount {
            email: suzatary_testkit::world::mail::account_email("gmail"),
            subdir: "gmail".to_owned(),
            sync: Sync::Plugin(ByPlugin {
                plugin: "gmail".to_owned(),
                inbox_folders: Folders::inbox(),
                kept_folders: Vec::new(),
            }),
        };
        let tables = [
            table(
                "googlecalendar",
                &format!("account = {:?}", account.email.as_str()),
            ),
            table("googlecalendar2", "account = \"bea@example.test\""),
        ];
        let read = tables
            .iter()
            .map(|held| reads_of(Provider::Google, held, &account, &tables))
            .collect::<Vec<_>>();
        assert_eq!(read, vec![true, false]);
    }
}
