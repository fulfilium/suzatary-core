//! `/api/mail/*` over a faked `Mailbox` (notmuch is not in CI): everything above that door is
//! real, read as this box throughout.

use crate::common;

use common::Fakes;
use suzatary_held::message_part::MailHeader;
use suzatary_mail::mail::{MailLink, MailMessage, MailRow};

fn a_row(hash: &str, account: &str) -> MailRow {
    MailRow {
        hash: hash.to_owned(),
        id: format!("{hash}@example.com"),
        sender: "counsel@example.com".to_owned(),
        subject: "Permit renewal for case 12345".to_owned(),
        date: None,
        container: "inbox".to_owned(),
        account: account.to_owned(),
        disposition: suzatary_mail::mail::Disposed::Undecided,
        held: suzatary_held::held_value::Kinds::empty(),
    }
}

fn a_message(hash: &str) -> MailMessage {
    MailMessage {
        row: a_row(hash, "ada@university.example"),
        thread: "000000000000c3fb".to_owned(),
        headers: vec![
            MailHeader {
                name: "From".to_owned(),
                value: "counsel@example.com".to_owned(),
            },
            MailHeader {
                name: "Subject".to_owned(),
                value: "Permit renewal for case 12345".to_owned(),
            },
        ],
        body: "The permit is due.".to_owned(),
        truncated: false,
        links: vec![MailLink {
            url: "https://example.com/permit".to_owned(),
            label: "Upload documents".to_owned(),
        }],
    }
}

fn start_with(mailbox: common::FakeMailbox) -> String {
    let fakes = Fakes::new("mail").mailbox(mailbox);
    let deployment = common::deployment([], []);
    common::start(
        std::sync::Arc::new(fakes),
        deployment,
        common::loopback_is_this_box(),
    )
}

/// A limit is capped, a bad one is refused, and a search with no query is a 400, not the whole
/// corpus.
#[test]
fn the_limit_is_capped_and_an_empty_search_is_refused() {
    let base = start_with(common::FakeMailbox::new());
    let response = common::get(&format!("{base}/api/mail/inbox?limit=100000"));
    assert_eq!(common::status(&response), 200);
    for bad in ["0", "-3", "many"] {
        let response = common::get(&format!("{base}/api/mail/inbox?limit={bad}"));
        assert_eq!(common::status(&response), 400, "{bad}");
    }
    for path in ["/api/mail/search", "/api/mail/search?q=%20"] {
        assert_eq!(
            common::status(&common::get(&format!("{base}{path}"))),
            400,
            "{path}"
        );
    }
}

#[test]
fn the_todos_a_message_produced_come_back_with_it() {
    let hash = common::AGENTS_TODO_MESSAGE_HASH;
    let mailbox = common::FakeMailbox::new().with_message(hash, a_message(hash));
    let base = start_with(mailbox);
    let mut response = common::get(&format!("{base}/api/mail/message/{hash}"));
    assert_eq!(common::status(&response), 200, "{}", response.status());
    let body = common::body_json(&mut response);
    let todos: Vec<&str> = body["todos"]
        .as_array()
        .expect("todos")
        .iter()
        .map(|t| t["todo"].as_str().unwrap_or_default())
        .collect();
    assert_eq!(todos, vec!["email-harrow"]);
}

/// With the message gone (its account removed with its mail), the message and its thread read as
/// no longer stored and the todo citing it still reads whole.
#[test]
fn every_reading_tolerates_a_message_no_longer_stored() {
    let hash = common::AGENTS_TODO_MESSAGE_HASH;
    let base = start_with(common::FakeMailbox::new());
    let mut message = common::get(&format!("{base}/api/mail/message/{hash}"));
    assert_eq!(common::status(&message), 404);
    let said = common::body_json(&mut message)["error"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    assert!(
        said.starts_with(suzatary_triage::mail::gone::SAID),
        "{said}"
    );
    assert!(
        said.contains("“"),
        "the subject a todo recorded is named: {said}"
    );
    let mut thread = common::get(&format!("{base}/api/mail/thread/000000000000c3fb"));
    assert_eq!(common::status(&thread), 404);
    assert!(
        common::body_json(&mut thread)["error"]
            .as_str()
            .is_some_and(|said| said.starts_with(suzatary_triage::mail::gone::SAID))
    );
    let todo = common::get(&format!("{base}/api/todo/email-harrow"));
    assert_eq!(common::status(&todo), 200, "the todo citing it still reads");
}

#[test]
fn an_id_that_would_be_notmuch_syntax_is_refused_before_the_corpus() {
    let mailbox = common::FakeMailbox::new();
    let fakes = Fakes::new("mail-syntax").mailbox(mailbox);
    let caps = std::sync::Arc::new(fakes);
    let deployment = common::deployment([], []);
    let base = common::start(
        std::sync::Arc::clone(&caps),
        deployment,
        common::loopback_is_this_box(),
    );
    for bad in ["a b@x", "a\"b@x", "a*@x", "a(b)@x", "ab"] {
        let response = common::get(&format!(
            "{base}/api/mail/message/{}",
            urlencoding_lite(bad)
        ));
        assert_eq!(common::status(&response), 400, "{bad}");
    }
    assert_eq!(caps.mailbox.asked_messages(), Vec::<String>::new());
}

#[test]
fn every_mail_route_is_a_read() {
    let base = start_with(common::FakeMailbox::new());
    for path in [
        "/api/mail/inbox",
        "/api/mail/search?q=permit",
        &format!("/api/mail/message/{}", common::AGENTS_TODO_MESSAGE_HASH),
        "/api/mail/thread/000000000000c3fb",
        "/api/mail/subjects?of=mail:abcdef",
    ] {
        let response = common::agent()
            .post(format!("{base}{path}"))
            .send_json(serde_json::json!({}))
            .expect("the request completes");
        // A POST to a read route has no handler, so axum answers 405.
        assert_eq!(common::status(&response), 405, "{path}");
    }
}

fn urlencoding_lite(text: &str) -> String {
    text.chars()
        .map(|c| match c {
            ' ' => "%20".to_owned(),
            '"' => "%22".to_owned(),
            '*' => "%2A".to_owned(),
            '(' => "%28".to_owned(),
            ')' => "%29".to_owned(),
            other => other.to_string(),
        })
        .collect()
}

/// One ask names a mail the box holds, one it does not, and a conversation; each answers in its
/// place, and a name that is neither a mail nor a thread refuses the whole ask.
#[test]
fn one_ask_names_the_subjects_of_many_mails_and_threads() {
    let hash = "0a1b2c3d4e5f";
    let mut mailbox = common::FakeMailbox::new().with_message(hash, a_message(hash));
    mailbox
        .threads
        .insert("000000000000c3fb".to_owned(), vec![a_message(hash)]);
    let base = start_with(mailbox);
    let mut response = common::get(&format!(
        "{base}/api/mail/subjects?of=mail:{hash},mail:abcdef,thread:000000000000c3fb,thread:0123"
    ));
    assert_eq!(common::status(&response), 200, "{}", response.status());
    assert_eq!(
        common::body_json(&mut response)["subjects"],
        serde_json::json!([
            "Permit renewal for case 12345",
            null,
            "Permit renewal for case 12345",
            null
        ])
    );
    for bad in ["todo:life/x", "mail:zz", "nothing"] {
        let response = common::get(&format!("{base}/api/mail/subjects?of={bad}"));
        assert_eq!(common::status(&response), 400, "{bad}");
    }
}
