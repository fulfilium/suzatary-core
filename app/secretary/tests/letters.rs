//! A letter is filed only on the last word of each thread its sources name.

use crate::calls::{chain, deployment};
use crate::mailbox::Sent;

use serde_json::{Map, Value, json};
use suzatary_base::capability::Nothing;
use suzatary_held::message_part::MailHeader;
use suzatary_inbox::secretary::inbox_event::InboxEvent;
use suzatary_mail::mail::{Disposed, MailMessage, MailRow};
use suzatary_secretary::secretary::{Bound, Secretary};
use suzatary_stores::stores::InMemory;

/// The one account, and so the owner's address.
const OWNER: &str = "a@b.test";
const ADA: &str = "ada@example.test";

/// Each message by its hash's digit, its thread, its sender and the day it was sent. The owner
/// wrote the last word of `rent`, Ada the last word of `form`.
const HELD: [(char, &str, &str, u8); 4] = [
    ('1', "rent", ADA, 1),
    ('2', "rent", OWNER, 2),
    ('3', "form", OWNER, 1),
    ('4', "form", ADA, 3),
];

fn held(digit: char, thread: &str, sender: &str, day: u8) -> MailMessage {
    let date = format!("{day} Dec 2026 09:00:00 +0000");
    MailMessage {
        row: MailRow {
            hash: digit.to_string().repeat(64),
            id: format!("{digit}@example.test"),
            sender: sender.to_owned(),
            subject: "Hello".to_owned(),
            date: chrono::DateTime::parse_from_rfc2822(&date)
                .ok()
                .map(|at| at.to_utc()),
            container: "INBOX".to_owned(),
            account: OWNER.to_owned(),
            disposition: Disposed::Undecided,
            held: suzatary_held::held_value::Kinds::default(),
        },
        thread: thread.to_owned(),
        headers: vec![MailHeader {
            name: "Date".to_owned(),
            value: date,
        }],
        body: String::new(),
        truncated: false,
        links: Vec::new(),
    }
}

fn drafted(index: &Sent, sources: &[&str]) -> Result<Value, String> {
    let conversations = suzatary_stores::stores::conversations::InMemory::default();
    let inbox = InMemory::<InboxEvent>::default();
    suzatary_lines::secretary::conversations::open_default(
        conversations.conversations(),
        &Nothing,
        Secretary::nothing().clock.now(),
    )
    .expect("opened");
    let policy = chain();
    let chains = [Bound {
        name: "life",
        caps: Secretary {
            mail: index,
            inbox: &inbox,
            conversations: conversations.conversations(),
            ..Secretary::nothing()
        },
        policy: &policy,
    }];
    let Value::Object(args): Value = json!({
        "account": OWNER,
        "to": ADA,
        "subject": "Hello",
        "body": "Hello.",
        "why": "Ada asked",
        "sources": sources.join(", "),
    }) else {
        unreachable!("an object");
    };
    let args: Map<String, Value> = args;
    suzatary_secretary::secretary::call(
        &deployment(),
        &suzatary_connect::settings::Settables::default(),
        &chains,
        &suzatary_base::conversation_id::DEFAULT.clone(),
        "propose_email",
        &args,
    )
    .map(|answer| answer.value)
    .map_err(|refusal| refusal.to_string())
}

#[test]
fn a_letter_is_filed_only_on_the_last_word_of_each_thread_it_names() {
    let reads = &Sent::Holding(
        HELD.into_iter()
            .map(|(digit, thread, sender, day)| held(digit, thread, sender, day))
            .collect(),
    );
    let unreadable = &Sent::Unreadable;
    // The index, the sources, and the message a refusal names.
    let cases: &[(&Sent, &[&str], Option<&str>)] = &[
        (reads, &["todo:life/alpha"], None),
        (reads, &["mail:999999"], None),
        (reads, &["mail:444444"], None),
        (reads, &["mail:111111", "mail:222222"], None),
        (reads, &["mail:222222", "mail:444444"], None),
        (reads, &["thread:form", "mail:444444"], None),
        // Ada wrote the last word, and then the owner did.
        (reads, &["mail:333333"], Some("444444")),
        (reads, &["mail:111111"], Some("222222")),
        (reads, &["mail:222222", "mail:333333"], Some("444444")),
        (reads, &["thread:rent"], Some("222222")),
        (unreadable, &["mail:111111"], None),
    ];
    for (index, sources, unnamed) in cases {
        let answer = drafted(index, sources);
        match (unnamed, answer) {
            (Some(last), Err(refused)) => {
                assert!(
                    refused.contains(&format!("mail:{last}")),
                    "{sources:?}: {refused}"
                );
            }
            (None, Ok(filed)) => assert_eq!(
                filed.get("unchecked").is_some(),
                matches!(index, Sent::Unreadable),
                "{sources:?}: {filed}"
            ),
            (_, answer) => panic!("{sources:?}: {answer:?}"),
        }
    }
}
