//! The hourly walk over waiting cards (`secretary::done_elsewhere`): what closes one.

use chrono::NaiveDate;
use prodrome_data::event::Actor;
use suzatary_base::capability::{Datetime, Nothing};
use suzatary_base::conversation_id::ConversationId;
use suzatary_base::reference::ProposalRef;
use suzatary_base::zone::Zone;
use suzatary_cards::secretary::done_elsewhere::{RULES, Records, Rule, settle};
use suzatary_google::calendar::{
    Attendees, CalendarName, Content, Day, Entry, OccurrenceId, Status, When,
};
use suzatary_held::mail_error::MailError;
use suzatary_held::message_part::MailHeader;
use suzatary_inbox::secretary::acts::Act;
use suzatary_inbox::secretary::calendar_insert::CalendarInsert;
use suzatary_inbox::secretary::inbox;
use suzatary_inbox::secretary::inbox::{Asked, Price, ProposalId};
use suzatary_inbox::secretary::inbox_event::{InboxEvent, Said};
use suzatary_inbox::secretary::proposal::Draft;
use suzatary_inbox::secretary::proposal::Proposal;
use suzatary_inbox::secretary::proposal::Reasons;
use suzatary_inbox::secretary::proposer::Proposer;
use suzatary_inbox::secretary::tap_answer::TapAnswer;
use suzatary_mail::mail::mailbox::{Mailbox, Named, Query};
use suzatary_mail::mail::{AttachmentMeta, Disposed, MailMessage, MailRow};
use suzatary_store::store::{Prodrome, StoreError};
use suzatary_stores::stores::InMemory;

fn at(day: u32, hour: u32) -> Datetime {
    Datetime::new(2026, 11, day, hour, 0, 0, 0).expect("an instant")
}

fn day(d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(2026, 11, d).expect("a day")
}

fn timed(d: u32, hour: u32) -> When {
    When::timed(
        day(d).and_hms_opt(hour, 0, 0).expect("a time"),
        day(d).and_hms_opt(hour + 1, 0, 0).expect("a time"),
    )
    .expect("an interval")
}

/// Files `proposal` on the first of the month at 09:00, its reasons naming `source`.
fn filed(
    inbox: &InMemory<InboxEvent>,
    index: usize,
    proposal: Proposal,
    source: &str,
) -> ProposalId {
    inbox::ask(
        inbox,
        Asked {
            proposer: Proposer::Secretary,
            proposal,
            reasons: Reasons::new(
                "the owner asked",
                vec![source.parse().expect("a reference")],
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

fn reply() -> Proposal {
    Proposal::Email(Draft {
        account: "ada@example.test".to_owned(),
        to: vec!["Bo <bo@example.test>".to_owned()],
        cc: vec!["ada.lovelace@example.test".to_owned()],
        subject: "Re: the minutes".to_owned(),
        body: "Attached.".to_owned(),
        attachments: Vec::new(),
    })
}

fn meeting(when: When) -> Proposal {
    Proposal::Act(Act::CalendarEvent(CalendarInsert {
        account: suzatary_mail::mail::address::EmailAddress::new("ada@example.test")
            .expect("an address"),
        provider: suzatary_google::calendar::Provider::Google,
        event: suzatary_google::calendar::NewEvent::new("Dentist", when, "").expect("an event"),
    }))
}

/// Threads by id, each message `(sender, To or Cc, its address, Date header)`; `down` answers no
/// read.
#[derive(Default)]
struct Mail {
    threads: Vec<(&'static str, Vec<Sent>)>,
    down: bool,
}

type Sent = (&'static str, &'static str, &'static str, &'static str);

const NEXT_DAY: &str = "02 Nov 2026 08:00:00 +0000";

impl Mail {
    fn read(&self, thread: &str) -> Result<Vec<MailMessage>, MailError> {
        if self.down {
            return Err(MailError::Unreachable("the index is locked".to_owned()));
        }
        let Some((id, sent)) = self.threads.iter().find(|(id, _)| *id == thread) else {
            return Err(MailError::Absent {
                kind: "conversation",
                name: thread.to_owned(),
            });
        };
        Ok(sent
            .iter()
            .map(|(sender, header, value, date)| MailMessage {
                row: MailRow {
                    hash: "abcdef0123".to_owned(),
                    id: "a@example.test".to_owned(),
                    sender: (*sender).to_owned(),
                    subject: "Re: the minutes".to_owned(),
                    date: None,
                    container: "Sent".to_owned(),
                    account: "ada@example.test".to_owned(),
                    disposition: Disposed::Undecided,
                    held: suzatary_base::finite::Set::default(),
                },
                thread: (*id).to_owned(),
                headers: [(*header, *value), ("Date", *date)]
                    .map(|(name, value)| MailHeader {
                        name: name.to_owned(),
                        value: value.to_owned(),
                    })
                    .to_vec(),
                body: String::new(),
                truncated: false,
                links: Vec::new(),
            })
            .collect())
    }
}

impl Mailbox for Mail {
    fn accounts(&self) -> Vec<String> {
        vec!["ada@example.test".to_owned()]
    }
    fn addresses(&self) -> Vec<String> {
        self.accounts()
    }
    fn message(&self, _hash: &str) -> Result<MailMessage, MailError> {
        self.read("minutes")?
            .into_iter()
            .next()
            .ok_or_else(|| MailError::Unreachable("the fixture's thread is empty".to_owned()))
    }
    fn thread(&self, thread: &str, _limit: usize) -> Result<Vec<MailMessage>, MailError> {
        self.read(thread)
    }
    fn inbox(
        &self,
        account: Option<&str>,
        limit: usize,
        before: Option<Datetime>,
    ) -> Result<Vec<MailRow>, MailError> {
        Nothing.inbox(account, limit, before)
    }
    fn search(
        &self,
        query: &Query,
        account: Option<&str>,
        limit: usize,
        before: Option<Datetime>,
    ) -> Result<Vec<MailRow>, MailError> {
        Nothing.search(query, account, limit, before)
    }
    fn rows_named(&self, names: &[Named]) -> Result<Vec<Option<MailRow>>, MailError> {
        Nothing.rows_named(names)
    }
    fn attachments(&self, id: &str) -> Result<Vec<AttachmentMeta>, MailError> {
        Nothing.attachments(id)
    }
    fn stored(&self, id: &str, cap: u64) -> Result<suzatary_mail::mail::Stored, MailError> {
        Nothing.stored(id, cap)
    }
    fn attachment(
        &self,
        id: &str,
        name: &str,
    ) -> Result<suzatary_mail::mail::AttachmentFile, MailError> {
        Nothing.attachment(id, name)
    }
    fn read_attachment(
        &self,
        id: &str,
        name: &str,
    ) -> Result<suzatary_held::file_read::FileRead, MailError> {
        Nothing.read_attachment(id, name)
    }
}

/// The occurrences held, each `(uid, title, when, status)`; `None` is a calendar that does not read.
struct Held(Option<Vec<(String, &'static str, When, Status)>>);

impl suzatary_google::calendar::effect::Calendar for Held {
    fn days(&self, first: NaiveDate, _count: u32) -> Result<Vec<Day>, StoreError> {
        let Some(held) = &self.0 else {
            return Err(StoreError::Absent {
                what: "store",
                name: "calendar".to_owned(),
            });
        };
        let name = CalendarName::parse("PLUGIN_ICS_WORK").expect("a name");
        let entries = held
            .iter()
            .map(|(uid, title, when, status)| Entry {
                id: OccurrenceId::new(name.clone(), uid, "20261112").expect("an id"),
                content: Content::new(
                    (*title).to_owned(),
                    *when,
                    String::new(),
                    Attendees::of([] as [&str; 0], 0),
                    *status,
                    String::new(),
                )
                .expect("a content"),
                local: None,
                conflicted: false,
            })
            .collect();
        Ok(vec![Day {
            date: first,
            entries,
        }])
    }
}

/// Walks `inbox` with `rules`: what closed, and whether anything did not read.
fn walk(
    inbox: &InMemory<InboxEvent>,
    rules: &[Rule],
    mail: &Mail,
    calendar: &Held,
    now: Datetime,
) -> (Vec<ProposalId>, usize) {
    let records = Records {
        mail,
        sends_as: &["Ada.Lovelace@example.test".to_owned()],
        calendar,
        repositories: &Nothing,
        zone: Zone::UTC,
    };
    let swept = settle(inbox, rules, &records, now).expect("swept");
    (swept.closed, swept.unread.len())
}

/// An email card closes only for a mail its person sent after it was filed, to one of its
/// recipients, in a thread a source of the card names.
#[test]
fn the_mail_rule() {
    let ada = "ada@example.test";
    let bo = "Bo <bo@example.test>";
    let rows: [(&str, &str, &str, Sent, bool); 11] = [
        (
            "after, to the recipient",
            "thread:minutes",
            "minutes",
            (ada, "To", bo, NEXT_DAY),
            true,
        ),
        (
            "from an alias",
            "thread:minutes",
            "minutes",
            ("ada.lovelace@example.test", "To", bo, NEXT_DAY),
            true,
        ),
        (
            "before the filing, by a clock ahead of it",
            "thread:minutes",
            "minutes",
            (ada, "To", bo, "01 Nov 2026 12:00:00 +0500"),
            false,
        ),
        (
            "only an address of the person shared",
            "thread:minutes",
            "minutes",
            (ada, "Cc", "ada.lovelace@example.test", NEXT_DAY),
            false,
        ),
        (
            "in copy",
            "thread:minutes",
            "minutes",
            (ada, "Cc", bo, NEXT_DAY),
            true,
        ),
        (
            "the source is a message",
            "mail:abcdef0123",
            "minutes",
            (ada, "To", bo, NEXT_DAY),
            true,
        ),
        (
            "before the filing",
            "thread:minutes",
            "minutes",
            (ada, "To", bo, "01 Nov 2026 08:00:00 +0000"),
            false,
        ),
        (
            "another thread",
            "thread:budget",
            "minutes",
            (ada, "To", bo, NEXT_DAY),
            false,
        ),
        (
            "to somebody else",
            "thread:minutes",
            "minutes",
            (ada, "To", "cy@example.test", NEXT_DAY),
            false,
        ),
        (
            "sent by another",
            "thread:minutes",
            "minutes",
            ("cy@example.test", "To", bo, NEXT_DAY),
            false,
        ),
        (
            "no thread named",
            "briefing:2026-11-12",
            "minutes",
            (ada, "To", bo, NEXT_DAY),
            false,
        ),
    ];
    for (row, source, thread, sent, closes) in rows {
        let inbox = InMemory::<InboxEvent>::default();
        let id = filed(&inbox, 0, reply(), source);
        let mail = Mail {
            threads: vec![(thread, vec![sent])],
            down: false,
        };
        let (closed, unread) = walk(&inbox, &RULES, &mail, &Held(Some(Vec::new())), at(3, 0));
        assert_eq!(closed, if closes { vec![id] } else { Vec::new() }, "{row}");
        assert_eq!(unread, 0, "{row}");
    }
}

#[test]
fn an_unread_mailbox_closes_nothing_and_is_said_once() {
    let inbox = InMemory::<InboxEvent>::default();
    filed(&inbox, 0, reply(), "thread:minutes");
    filed(&inbox, 1, reply(), "thread:minutes");
    let down = Mail {
        threads: Vec::new(),
        down: true,
    };
    let walked = walk(&inbox, &RULES, &down, &Held(Some(Vec::new())), at(3, 0));
    assert_eq!(walked, (Vec::new(), 1));
}

/// A tapped card is its tap's to end, whatever the records say of it.
#[test]
fn a_tapped_card_is_left_to_its_tap() {
    let inbox = InMemory::<InboxEvent>::default();
    let id = filed(&inbox, 0, reply(), "thread:minutes");
    inbox
        .append(InboxEvent {
            proposal: id,
            at: at(2, 9),
            actor: Actor::new("ada").expect("an actor"),
            said: Said::Tapped(TapAnswer::Perform {
                note: String::new(),
                always: false,
            }),
        })
        .expect("a tap");
    let mail = Mail {
        threads: vec![(
            "minutes",
            vec![("ada@example.test", "To", "bo@example.test", NEXT_DAY)],
        )],
        down: false,
    };
    let walked = walk(&inbox, &RULES, &mail, &Held(Some(Vec::new())), at(3, 0));
    assert_eq!(walked, (Vec::new(), 0));
}

/// A calendar card closes once the calendar holds its start and title, standing, not made by it.
#[test]
fn the_meeting_rule() {
    let asked = timed(12, 9);
    let all_day = When::all_day(day(12), day(13)).expect("a day");
    let rows = [
        (
            "the same start and title",
            None,
            "Dentist",
            asked,
            Status::Confirmed,
            true,
        ),
        ("tentative", None, "Dentist", asked, Status::Tentative, true),
        (
            "another start",
            None,
            "Dentist",
            timed(12, 10),
            Status::Confirmed,
            false,
        ),
        (
            "all day",
            None,
            "Dentist",
            all_day,
            Status::Confirmed,
            false,
        ),
        (
            "another title",
            None,
            "Optician",
            asked,
            Status::Confirmed,
            false,
        ),
        (
            "cancelled",
            None,
            "Dentist",
            asked,
            Status::Cancelled,
            false,
        ),
        (
            "the card's own",
            Some("@google.com"),
            "Dentist",
            asked,
            Status::Confirmed,
            false,
        ),
    ];
    for (row, own, title, when, status, closes) in rows {
        let inbox = InMemory::<InboxEvent>::default();
        let id = filed(&inbox, 0, meeting(asked), "briefing:2026-11-12");
        let uid = match own {
            Some(domain) => format!("{}{domain}", id.effect().as_str()),
            None => "elsewhere@example.test".to_owned(),
        };
        let calendar = Held(Some(vec![(uid, title, when, status)]));
        let (closed, unread) = walk(&inbox, &RULES, &Mail::default(), &calendar, at(2, 0));
        assert_eq!(closed, if closes { vec![id] } else { Vec::new() }, "{row}");
        assert_eq!(unread, 0, "{row}");
    }
    let inbox = InMemory::<InboxEvent>::default();
    filed(&inbox, 0, meeting(asked), "briefing:2026-11-12");
    let walked = walk(&inbox, &RULES, &Mail::default(), &Held(None), at(2, 0));
    assert_eq!(walked, (Vec::new(), 1));
}

/// The same cards close whatever order the rules stand in, and a second walk closes nothing.
#[test]
fn a_walk_is_idempotent_and_the_order_of_the_rules_does_not_matter() {
    let mut reversed = RULES;
    reversed.reverse();
    let closed = [RULES, reversed].map(|rules| {
        let inbox = InMemory::<InboxEvent>::default();
        filed(&inbox, 0, reply(), "thread:minutes");
        filed(&inbox, 1, meeting(timed(12, 9)), "briefing:2026-11-12");
        filed(&inbox, 2, meeting(timed(20, 9)), "briefing:2026-11-12");
        let mail = Mail {
            threads: vec![(
                "minutes",
                vec![("ada@example.test", "To", "bo@example.test", NEXT_DAY)],
            )],
            down: false,
        };
        let calendar = Held(Some(vec![(
            "x@example.test".to_owned(),
            "Dentist",
            timed(12, 9),
            Status::Confirmed,
        )]));
        // By the 13th the first meeting has also ended, so two rules hold of it.
        let (mut closed, _) = walk(&inbox, &rules, &mail, &calendar, at(13, 0));
        assert_eq!(
            walk(&inbox, &rules, &mail, &calendar, at(13, 0)).0,
            Vec::new()
        );
        closed.sort();
        closed
    });
    assert_eq!(closed[0].len(), 2);
    assert_eq!(closed[0], closed[1]);
}

/// A timed event's card closes at its end, an all-day one's when the owner's day after its last
/// begins, and not before.
#[test]
fn a_calendar_card_lapses_once_its_event_has_ended() {
    let inbox = InMemory::<InboxEvent>::default();
    let source = "briefing:2026-11-12";
    let timed = filed(&inbox, 0, meeting(timed(12, 9)), source);
    let all_day = filed(
        &inbox,
        1,
        meeting(When::all_day(day(12), day(13)).expect("a day")),
        source,
    );
    let held = Held(Some(Vec::new()));
    let closed = |now| walk(&inbox, &RULES, &Mail::default(), &held, now).0;
    assert_eq!(closed(at(12, 9)), Vec::new());
    assert_eq!(closed(at(12, 10)), vec![timed]);
    assert_eq!(closed(at(13, 0)), vec![all_day]);
}
