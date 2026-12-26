//! A letter is filed only on the last word of each thread its sources name.

use crate::calls::{chain, deployment};

use serde_json::{Map, Value, json};
use suzatary_base::capability::{Datetime, Nothing};
use suzatary_held::mail_error::MailError;
use suzatary_held::message_part::MailHeader;
use suzatary_inbox::secretary::inbox_event::InboxEvent;
use suzatary_mail::mail::mailbox::{Mailbox, Named, Query};
use suzatary_mail::mail::{AttachmentFile, AttachmentMeta, Disposed, MailMessage, MailRow};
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
    MailMessage {
        row: MailRow {
            hash: digit.to_string().repeat(64),
            id: format!("{digit}@example.test"),
            sender: sender.to_owned(),
            subject: "Hello".to_owned(),
            date: None,
            container: "INBOX".to_owned(),
            account: OWNER.to_owned(),
            disposition: Disposed::Undecided,
            held: suzatary_held::held_value::Kinds::default(),
        },
        thread: thread.to_owned(),
        headers: vec![MailHeader {
            name: "Date".to_owned(),
            value: format!("{day} Dec 2026 09:00:00 +0000"),
        }],
        body: String::new(),
        truncated: false,
        links: Vec::new(),
    }
}

#[derive(Clone, Copy)]
enum Index {
    Reads,
    Unreadable,
}

impl Index {
    fn messages(self) -> Result<impl Iterator<Item = MailMessage>, MailError> {
        match self {
            Self::Reads => Ok(HELD
                .into_iter()
                .map(|(digit, thread, sender, day)| held(digit, thread, sender, day))),
            Self::Unreadable => Err(MailError::Unreachable("the index is locked".to_owned())),
        }
    }
}

impl Mailbox for Index {
    fn addresses(&self) -> Vec<String> {
        self.accounts()
    }
    fn accounts(&self) -> Vec<String> {
        vec![OWNER.to_owned()]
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
    fn message(&self, id: &str) -> Result<MailMessage, MailError> {
        self.messages()?
            .find(|message| message.row.hash.starts_with(id))
            .ok_or_else(|| MailError::Absent {
                kind: "message",
                name: id.to_owned(),
            })
    }
    fn thread(&self, thread: &str, _limit: usize) -> Result<Vec<MailMessage>, MailError> {
        Ok(self
            .messages()?
            .filter(|message| message.thread == thread)
            .collect())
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
    fn attachment(&self, id: &str, name: &str) -> Result<AttachmentFile, MailError> {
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

fn drafted(index: Index, sources: &[&str]) -> Result<Value, String> {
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
            mail: &index,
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
    use Index::{Reads, Unreadable};
    // The index, the sources, and the message a refusal names.
    let cases: &[(Index, &[&str], Option<&str>)] = &[
        (Reads, &["todo:life/alpha"], None),
        (Reads, &["mail:999999"], None),
        (Reads, &["mail:444444"], None),
        (Reads, &["mail:111111", "mail:222222"], None),
        (Reads, &["mail:222222", "mail:444444"], None),
        (Reads, &["thread:form", "mail:444444"], None),
        // Ada wrote the last word, and then the owner did.
        (Reads, &["mail:333333"], Some("444444")),
        (Reads, &["mail:111111"], Some("222222")),
        (Reads, &["mail:222222", "mail:333333"], Some("444444")),
        (Reads, &["thread:rent"], Some("222222")),
        (Unreadable, &["mail:111111"], None),
    ];
    for (index, sources, unnamed) in cases {
        let answer = drafted(*index, sources);
        match (unnamed, answer) {
            (Some(last), Err(refused)) => {
                assert!(
                    refused.contains(&format!("mail:{last}")),
                    "{sources:?}: {refused}"
                );
            }
            (None, Ok(filed)) => assert_eq!(
                filed.get("unchecked").is_some(),
                matches!(index, Unreadable),
                "{sources:?}: {filed}"
            ),
            (_, answer) => panic!("{sources:?}: {answer:?}"),
        }
    }
}
