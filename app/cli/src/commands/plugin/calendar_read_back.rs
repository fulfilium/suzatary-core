//! The read-back of the calendar events a tap sent: after a sync of an account's calendar, each
//! card sent into the span the read lists is judged against what the store holds, and one the
//! calendar does not hold is a todo on the upkeep chain that names the card.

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
use suzatary_record::todo::{Deadline, Price, TodoFields};
use suzatary_services::plugin::Manifest;

use crate::commands::todo::{Added, Authoring};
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
            let Proposal::Act(Act::CalendarEvent {
                account: tapped,
                provider: at,
                event,
            }) = &object.asked.proposal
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

/// The cards `read` does not find though it lists their span and began long enough after them.
fn missing<'c>(cards: &'c [Card], read: calendar::Read<'_>) -> Vec<&'c Card> {
    cards
        .iter()
        .filter(|card| card.sent.read_back(read) == ReadBack::Missing)
        .collect()
}

/// The todo that names a card whose event the calendar does not hold, under an id of the card, so
/// a later read files nothing again.
fn filing(card: &Card, category: &str) -> (String, TodoFields) {
    let day = match card.sent.when {
        calendar::When::Timed { start, .. } => start.date(),
        calendar::When::AllDay { start, .. } => start,
    };
    let id = format!("calendarmissing{}", card.id);
    let fields = TodoFields {
        body: format!("Check that the calendar holds the event of {}", card.asked),
        rationale: "The box added this event on the owner's tap, and the calendar does not list \
                    it, so the owner may miss it: a consequence within weeks."
            .to_owned(),
        kind: "todo".to_owned(),
        category: category.to_owned(),
        price: Price::Deadline(Deadline {
            end_date: day,
            start_percent: 60,
            end_percent: 40,
            lead_up: Some(chrono::Duration::weeks(2)),
            start_date: None,
        }),
        detail: format!(
            "The card {} added event {} to the calendar of {}, and a read of that calendar ten \
             minutes or more later does not list it. Look in the calendar, and add the event by \
             hand if it is not there. A tap on the card again sends it again under the same \
             name, so the calendar holds it once.",
            card.asked, card.sent.event, card.whose
        ),
        waiting_on: String::new(),
    };
    (id, fields)
}
/// After a sync of the calendar table `table` whose read began at `began` and was stored: judge
/// each calendar card a tap sent into the span the read lists, and file a todo on the upkeep chain
/// for each the calendar does not hold. The lines say what could not be done, never what went well.
pub(crate) fn read_back(
    instance: &Instance,
    table: &Manifest,
    began: NaiveDateTime,
) -> Vec<String> {
    let Some(provider) = Provider::reading(table) else {
        return Vec::new();
    };
    let accounts: Vec<&MailAccount> = (instance.mail.accounts.accounts().iter())
        .filter(|account| {
            (provider.calendar_table(&account.sync, &instance.plugins.manifests))
                .is_some_and(|reader| reader.name() == table.name())
        })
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
    let mut lines = Vec::new();
    for account in accounts {
        let cards = performed(&fold, (account, provider), from);
        for card in missing(&cards, read) {
            lines.extend(file(instance, card).err());
        }
    }
    lines
}

/// File the todo for `card` on the upkeep chain; a todo filed by an earlier read stands.
fn file(instance: &Instance, card: &Card) -> Result<(), String> {
    let Some(upkeep) = &instance.deployment.upkeep else {
        return Err(format!(
            "{} is missing from the calendar, and no [upkeep] chain files it",
            card.asked
        ));
    };
    let category = (instance.deployment.categories.iter())
        .max_by_key(|(_, rank)| **rank)
        .map_or("", |(name, _)| name.as_str());
    let (id, fields) = filing(card, category);
    let authoring = Authoring {
        id,
        body: fields.body,
        rationale: fields.rationale,
        kind: fields.kind,
        category: fields.category,
        price: fields.price,
        detail: fields.detail,
        waiting_on: fields.waiting_on,
        parent: None,
        actor: suzatary_secretary::secretary::WRITES_AS.actor().to_owned(),
    };
    let ended = instance.chain(Some(upkeep.as_str())).and_then(|chain| {
        crate::commands::todo::added(instance, chain, &instance.signers(), &authoring)
    });
    match ended {
        Ok(Added::Filed | Added::Taken(_)) => Ok(()),
        Err(unfiled) => Err(format!(
            "{} is missing, and its todo was not filed: {unfiled}",
            card.asked
        )),
    }
}

#[cfg(test)]
mod tests {
    use chrono::{Duration, NaiveDate};
    use suzatary_api::authored::{self, Writing};
    use suzatary_api::wire::NewTodo;
    use suzatary_base::capability::{Datetime, Parses};
    use suzatary_base::effect_name::EffectName;
    use suzatary_base::refusal::Status;
    use suzatary_google::calendar::{CalendarName, OccurrenceId, When};
    use suzatary_signatures::believed::Preview;

    use super::*;

    fn instant(day: u32, hour: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(2026, 12, day)
            .and_then(|day| day.and_hms_opt(hour, 0, 0))
            .expect("an instant")
    }

    fn card(proposal: &str) -> Card {
        Card {
            asked: ProposalRef {
                conversation: suzatary_base::conversation_id::DEFAULT.clone(),
                index: 0,
            },
            id: ProposalId::new(proposal).expect("an id"),
            sent: calendar::Sent {
                event: EffectName::of_proposal(proposal),
                when: When::timed(instant(14, 9), instant(14, 10)).expect("a span"),
                at: instant(11, 9),
            },
            whose: "ada@example.test".to_owned(),
        }
    }

    /// After a sync, a card whose event the store holds is found and files nothing; one it does
    /// not hold is missing and files a todo of its own on the upkeep chain, which a later read of
    /// the same card does not file again.
    #[test]
    fn a_card_the_calendar_does_not_hold_files_one_upkeep_todo() {
        let (found, lost) = (
            card("p0123456789abcdef0123456789abcdef"),
            card("p1123456789abcdef0123456789abcdef"),
        );
        let calendar = CalendarName::parse("PLUGIN_GOOGLECALENDAR_ADA").expect("a calendar");
        let held = [OccurrenceId::new(
            calendar,
            &format!("{}@example.test", found.sent.event),
            "20261214T090000Z",
        )
        .expect("an id")];
        let began = instant(11, 12);
        let read = calendar::Read {
            began,
            from: began - Duration::days(7),
            to: began + Duration::days(90),
            held: &held,
        };
        let cards = [found, lost.clone()];
        assert_eq!(missing(&cards, read), [&lost]);

        let (id, fields) = filing(&lost, "chores");
        let new = NewTodo {
            fields,
            id: Some(id),
            parent: None,
        };
        let at = Datetime::new(2026, 12, 11, 12, 0, 0, 0).expect("an instant");
        let untrusted = prodrome_data::policy::Untrusted::none();
        let writing = Writing {
            chain: "ops",
            untrusted: &untrusted,
            categories: &["chores"],
            zone: suzatary_base::zone::Zone::UTC,
        };
        let mut chain = Preview::chain(&[]);
        let filed = authored::add(chain.sides(), &new, at, "assistant", writing, &Parses)
            .expect("the todo is admitted");
        for event in filed.into_events() {
            chain.ahead(event).expect("it lands");
        }
        let again = authored::add(chain.sides(), &new, at, "assistant", writing, &Parses)
            .expect_err("the card's todo exists");
        assert_eq!(again.status(), Status::Conflict);
    }
}
