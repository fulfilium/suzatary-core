//! A calendar card lapses once its event has ended (`secretary::lapsed`).
use chrono::NaiveDate;
use suzatary_base::capability::Datetime;
use suzatary_base::capability::Nothing;
use suzatary_base::conversation_id::ConversationId;
use suzatary_base::reference::ProposalRef;
use suzatary_base::zone::Zone;
use suzatary_cards::secretary::done_elsewhere::{RULES, Records, Swept, settle};
use suzatary_google::calendar::When;
use suzatary_inbox::secretary::acts::Act;
use suzatary_inbox::secretary::calendar_insert::CalendarInsert;
use suzatary_inbox::secretary::inbox;
use suzatary_inbox::secretary::inbox::{Asked, Price};
use suzatary_inbox::secretary::inbox_event::InboxEvent;
use suzatary_inbox::secretary::inbox_reading::Reading;
use suzatary_inbox::secretary::proposal::Proposal;
use suzatary_inbox::secretary::proposal::Reasons;
use suzatary_inbox::secretary::proposer::Proposer;
use suzatary_inbox::secretary::responded::Responded;
use suzatary_inbox::secretary::responded::Withdrawal;
use suzatary_stores::stores::InMemory;

fn at(day: u32, hour: u32) -> Datetime {
    Datetime::new(2026, 11, day, hour, 0, 0, 0).expect("an instant")
}

fn card(inbox: &InMemory<InboxEvent>, index: usize, when: When) -> inbox::ProposalId {
    let event = suzatary_google::calendar::NewEvent::new("Dentist", when, "").expect("an event");
    inbox::ask(
        inbox,
        Asked {
            proposer: Proposer::Secretary,
            proposal: Proposal::Act(Act::CalendarEvent(CalendarInsert {
                account: suzatary_mail::mail::address::EmailAddress::new("ada@example.test")
                    .expect("an address"),
                provider: suzatary_google::calendar::Provider::Google,
                event,
            })),
            reasons: Reasons::new(
                "the owner asked",
                vec!["briefing:2026-11-12".parse().expect("a reference")],
            )
            .expect("reasons"),
            asked: ProposalRef {
                conversation: ConversationId::new("default").expect("a slug"),
                index,
            },
            price: Price::unpriced(),
        },
        &suzatary_lines::secretary::transcript::writer(),
        at(1, 9),
    )
    .expect("filed")
}

fn withdrawn(inbox: &InMemory<InboxEvent>, id: &inbox::ProposalId) -> bool {
    let fold = inbox::fold(inbox).expect("reads");
    matches!(
        &fold.get(id).expect("held").reading,
        Reading::One(answer)
            if matches!(answer.response, Responded::Withdrawn(Withdrawal::NoLongerNeeded { .. }))
    )
}

fn sweep(inbox: &InMemory<InboxEvent>, zone: Zone, now: Datetime) -> Swept {
    let records = Records {
        repositories: &Nothing,
        zone,
    };
    settle(inbox, &RULES, &records, now).expect("swept")
}

/// A timed event's card closes at its end, an all-day one's when the owner's day after its last
/// begins, and not before.
#[test]
fn a_calendar_card_lapses_once_its_event_has_ended() {
    let inbox = InMemory::<InboxEvent>::default();
    let day = |d| NaiveDate::from_ymd_opt(2026, 11, d).expect("a day");
    let timed = card(
        &inbox,
        0,
        When::timed(
            day(12).and_hms_opt(9, 0, 0).expect("a time"),
            day(12).and_hms_opt(10, 0, 0).expect("a time"),
        )
        .expect("an interval"),
    );
    let all_day = card(&inbox, 1, When::all_day(day(12), day(13)).expect("a day"));
    let zone = Zone::UTC;

    let early = sweep(&inbox, zone, at(12, 9));
    assert!(early.closed.is_empty(), "{early:?}");
    let after_timed = sweep(&inbox, zone, at(12, 10));
    assert_eq!(after_timed.closed, vec![timed.clone()]);
    assert!(withdrawn(&inbox, &timed));
    assert!(!withdrawn(&inbox, &all_day));
    let next_day = sweep(&inbox, zone, at(13, 0));
    assert_eq!(next_day.closed, vec![all_day.clone()]);
    assert!(withdrawn(&inbox, &all_day));
    assert!(sweep(&inbox, zone, at(14, 0)).closed.is_empty());
}
