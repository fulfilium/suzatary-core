//! A proposed email carries the owner's own files, over a real server with a
//! scripted model and a fake mailbox: `propose_email` reads each source now and
//! records its name, type, size and SHA-256, and refuses a source that is
//! missing, outside the allowed Drive folders, or over the cap.

use crate::common;
use common::ada;

use std::sync::Arc;

use common::{FakeMailbox, FakeModel, Fakes};
use suzatary_held::secretary::attachment_source::AttachmentSource;
use suzatary_inbox::secretary::proposal::Proposal;
use suzatary_mail::mail::{AttachmentFile, MailMessage, MailRow};

const NOTICE: &[u8] = b"%PDF-1.7\n1 0 obj << /Type /Catalog >> endobj\n%%EOF\n";

fn message(id: &str) -> MailMessage {
    MailMessage {
        row: MailRow {
            hash: "a1b2c3d4e5f6a1b2".to_owned(),
            id: id.to_owned(),
            sender: "notices@example.test".to_owned(),
            subject: "Approval notice".to_owned(),
            date: None,
            container: "inbox".to_owned(),
            account: "ada@example.com".to_owned(),
            disposition: suzatary_mail::mail::Disposed::Undecided,
            held: suzatary_held::held_value::Kinds::empty(),
        },
        thread: "000000000000c3fb".to_owned(),
        headers: Vec::new(),
        body: "Your notice is attached.".to_owned(),
        truncated: false,
        links: Vec::new(),
    }
}

fn mailbox() -> FakeMailbox {
    FakeMailbox::new()
        .with_message("a1b2c3d4e5f6a1b2", message("notice@example.test"))
        .with_message("notice@example.test", message("notice@example.test"))
        .with_attachment_file(
            "notice@example.test",
            AttachmentFile {
                name: "notice.pdf".to_owned(),
                mime: "application/pdf".to_owned(),
                content: NOTICE.to_vec(),
            },
        )
}

fn proposing(attach: &str) -> String {
    format!(
        r#"{{"say": "Drafted the reply with the notice.", "calls": [
            {{"verb": "propose_email", "args": {{
                "account": "ada@example.com", "to": "counsel@example.test",
                "subject": "The approval notice", "body": "The notice is attached.",
                "why": "Counsel asked for the approval notice.",
                "sources": "mail:a1b2c3d4e5f6", "attach": {attach}
            }}}}
        ]}}"#
    )
}

fn exchange(base: &str, said: &str) -> serde_json::Value {
    common::exchange(base, "The notice", said).1
}

fn proposal_answers(payload: &serde_json::Value) -> Vec<(String, bool)> {
    payload["turns"]
        .as_array()
        .expect("turns")
        .iter()
        .filter(|turn| turn["who"] == "verb" && turn["verb"] == "propose_email")
        .map(|turn| {
            (
                turn["text"].as_str().unwrap_or_default().to_owned(),
                turn["outcome"]["is"] == "refused",
            )
        })
        .collect()
}

fn drafts(fakes: &Fakes) -> Vec<suzatary_inbox::secretary::proposal::Draft> {
    suzatary_inbox::secretary::inbox::fold(&fakes.inbox)
        .expect("the inbox reads")
        .objects()
        .filter_map(|object| match &object.asked.proposal {
            Proposal::Email(draft) => Some(draft.clone()),
            _ => None,
        })
        .collect()
}

fn scene(tag: &str, mailbox: FakeMailbox, attach: &str) -> (Arc<Fakes>, serde_json::Value) {
    let fakes = Arc::new(
        Fakes::new(tag)
            .whois(common::FakeWhois::new().naming(common::v4(), ada()))
            .mailbox(mailbox)
            .model(FakeModel::saying_owned([
                proposing(attach),
                r#"{"say": "Proposed."}"#.to_owned(),
            ])),
    );
    let base = common::start(Arc::clone(&fakes), common::ada_deployment(), Vec::new());
    let payload = exchange(&base, "reply to counsel with the approval notice");
    (fakes, payload)
}

/// A mail attachment is recorded by its message's notmuch id, with its digest:
/// the model named the message by its hash, and the record names it the way
/// that holds whether or not triage has seen it.
#[test]
fn a_mail_attachment_is_recorded_with_its_digest() {
    let (fakes, payload) = scene(
        "attaching-mail",
        mailbox(),
        r#"[{"mail": "a1b2c3d4e5f6a1b2", "name": "notice.pdf"}]"#,
    );
    let answered = proposal_answers(&payload);
    let (text, refused) = answered.first().expect("one proposal");
    assert!(!refused, "{text}");
    assert!(text.contains("notice.pdf"), "{text}");

    let drafts = drafts(&fakes);
    let [draft] = drafts.as_slice() else {
        panic!("one draft: {drafts:?}");
    };
    let [attached] = draft.attachments.as_slice() else {
        panic!("one attachment: {draft:?}");
    };
    assert_eq!(
        attached.source,
        AttachmentSource::Mail {
            message: "notice@example.test".to_owned(),
            name: "notice.pdf".to_owned(),
        }
    );
    assert_eq!(attached.name, "notice.pdf");
    assert_eq!(attached.media, "application/pdf");
    assert_eq!(attached.size, NOTICE.len() as u64);
    assert_eq!(
        attached.sha256,
        suzatary_held::attachment::AttachmentId::of(NOTICE)
    );
}

/// A source that is missing, is a URL, is a Drive file outside the allowed folders, or takes
/// the total over 20 MB is refused in its own words, and nothing is proposed.
#[test]
fn a_source_that_is_missing_forbidden_or_over_the_cap_is_refused() {
    let big = |name: &str| AttachmentFile {
        name: name.to_owned(),
        mime: "application/pdf".to_owned(),
        content: vec![b'x'; 11 * 1024 * 1024],
    };
    let heavy = mailbox()
        .with_attachment_file("notice@example.test", big("scan-1.pdf"))
        .with_attachment_file("notice@example.test", big("scan-2.pdf"));
    for (tag, mailbox, attach, said) in [
        (
            "attaching-missing",
            mailbox(),
            r#"[{"mail": "notice@example.test", "name": "exhibit-b.pdf"}]"#,
            &["attach[0]", "exhibit-b.pdf"][..],
        ),
        (
            "attaching-url",
            mailbox(),
            r#"[{"url": "https://example.test/notice.pdf"}]"#,
            &["names no single source"][..],
        ),
        (
            "attaching-drive",
            mailbox(),
            r#"[{"drive": "/my-files/Private/passport.pdf"}]"#,
            &["not in a folder the owner allowed"][..],
        ),
        (
            "attaching-cap",
            heavy,
            r#"[{"mail": "notice@example.test", "name": "scan-1.pdf"},
                {"mail": "notice@example.test", "name": "scan-2.pdf"}]"#,
            &["20 MB"][..],
        ),
    ] {
        let (fakes, payload) = scene(tag, mailbox, attach);
        let answered = proposal_answers(&payload);
        let (text, refused) = answered.first().expect("one answer");
        assert!(refused, "{tag}: {text}");
        for fragment in said {
            assert!(text.contains(fragment), "{tag}: {text}");
        }
        assert!(drafts(&fakes).is_empty(), "{tag}: nothing was proposed");
    }
}

fn proposed(tag: &str) -> (Arc<Fakes>, common::Running, String) {
    let fakes = Arc::new(
        Fakes::new(tag)
            .whois(common::FakeWhois::new().naming(common::v4(), ada()))
            .mailbox(mailbox())
            .model(FakeModel::saying_owned([
                proposing(r#"[{"mail": "notice@example.test", "name": "notice.pdf"}]"#),
                r#"{"say": "Proposed."}"#.to_owned(),
            ])),
    );
    let running =
        common::Server::new(Arc::clone(&fakes), common::ada_deployment(), Vec::new()).start();
    let payload = exchange(&running.base, "reply to counsel with the approval notice");
    let id = payload["id"].as_str().expect("an id").to_owned();
    (fakes, running, id)
}

fn tap(base: &str, id: &str) -> serde_json::Value {
    let mut tapped = common::act_card(
        &format!("{base}/api/secretary/conversations/{id}/proposals/0/tap"),
        &serde_json::json!({}),
    );
    assert_eq!(common::status(&tapped), 200);
    common::body_json(&mut tapped)
}

/// The tap sends the bytes the card showed: fetched again, checked against the
/// recorded digest, and handed to the transport with their name and type.
#[test]
fn a_tap_sends_the_attachment_it_checked() {
    let (_fakes, running, id) = proposed("attaching-tap");
    let after = tap(&running.base, &id);
    assert_eq!(after["proposals"][0]["state"], "sent", "{after}");

    let parts = running.sent.parts();
    let [sent] = parts.as_slice() else {
        panic!("one send: {parts:?}");
    };
    let [part] = sent.as_slice() else {
        panic!("one attachment: {sent:?}");
    };
    assert_eq!(part.filename, "notice.pdf");
    assert_eq!(part.mime_type, "application/pdf");
    assert_eq!(part.content, NOTICE);
}

/// A file that changed since the card was shown, or a source that is gone, refuses the send,
/// naming the file; the transport is never asked.
#[test]
fn a_changed_or_missing_attachment_refuses_the_send_with_nothing_sent() {
    for (tag, said) in [
        (
            "attaching-changed",
            &[
                "notice.pdf changed since it was proposed",
                "nothing was sent",
            ][..],
        ),
        ("attaching-gone", &["notice.pdf on message"][..]),
    ] {
        let (fakes, running, id) = proposed(tag);
        if tag == "attaching-changed" {
            fakes.mailbox.replace_attachment_file(
                "notice@example.test",
                AttachmentFile {
                    name: "notice.pdf".to_owned(),
                    mime: "application/pdf".to_owned(),
                    content: b"%PDF-1.7\nsomething else\n%%EOF\n".to_vec(),
                },
            );
        } else {
            fakes
                .mailbox
                .attachment_files
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .clear();
        }
        let after = tap(&running.base, &id);
        let row = &after["proposals"][0];
        assert_eq!(row["state"], "failed", "{tag}: {row}");
        let outcome = row["outcome"].as_str().unwrap_or_default();
        for fragment in said {
            assert!(outcome.contains(fragment), "{tag}: {outcome}");
        }
        assert!(
            running.sent.sent().is_empty(),
            "{tag}: the transport was never asked"
        );
    }
}

/// An email whose attached file the owner erased sends nothing when it is tapped, and says why.
#[test]
fn an_erased_attachment_refuses_the_send_and_says_why() {
    use suzatary_held::attachment::AttachmentId;
    let file = AttachmentId::of(NOTICE);
    let fakes = Fakes::new("attaching-erased")
        .whois(common::FakeWhois::new().naming(common::v4(), ada()))
        .model(FakeModel::saying_owned([
            proposing(&format!(r#"[{{"upload": "{file}"}}]"#)),
            r#"{"say": "Proposed."}"#.to_owned(),
        ]));
    uploads(&fakes).insert(
        file.clone(),
        suzatary_held::upload::Upload::Here {
            media: suzatary_held::enclosed::Enclosure::Pdf,
            bytes: NOTICE.to_vec(),
        },
    );
    let fakes = Arc::new(fakes);
    let running =
        common::Server::new(Arc::clone(&fakes), common::ada_deployment(), Vec::new()).start();
    let payload = exchange(&running.base, "send the statement to counsel");
    let [(_, false)] = proposal_answers(&payload).as_slice() else {
        panic!("one proposal: {payload}");
    };
    uploads(&fakes).remove(&file);

    let after = tap(&running.base, payload["id"].as_str().expect("an id"));
    let row = &after["proposals"][0];
    assert_eq!(row["state"], "failed", "{row}");
    assert!(
        row["outcome"]
            .as_str()
            .is_some_and(|why| why.contains("is not on the box: it was erased")),
        "{row}"
    );
    assert!(running.sent.sent().is_empty());
}

fn uploads(
    fakes: &Fakes,
) -> std::sync::MutexGuard<
    '_,
    std::collections::HashMap<
        suzatary_held::attachment::AttachmentId,
        suzatary_held::upload::Upload,
    >,
> {
    fakes
        .files
        .uploads
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// A private file is attached unread and sent only on the tap: `propose_email` records it from
/// what the upload kept, the Drive untouched, and the tap fetches it there, checks its digest
/// and sends exactly those bytes.
#[test]
fn a_private_file_is_attached_unread_and_fetched_by_the_tap() {
    use suzatary_held::attachment::AttachmentId;
    let id = AttachmentId::of(NOTICE);
    let name = format!("{} w2.pdf", &id.as_str()[..8]);
    let drive = common::FakeDrive::new("attaching-private").holding_private(&name, NOTICE);
    let fakes = Fakes::new("attaching-private")
        .whois(common::FakeWhois::new().naming(common::v4(), ada()))
        .drive(&drive)
        .model(FakeModel::saying_owned([
            proposing(&format!(r#"[{{"upload": "{id}"}}]"#)),
            r#"{"say": "Proposed."}"#.to_owned(),
        ]));
    uploads(&fakes).insert(
        id.clone(),
        suzatary_held::upload::Upload::Private {
            media: suzatary_held::enclosed::Enclosure::Pdf,
            name: "w2.pdf".to_owned(),
            copy: suzatary_held::vault::PrivateCopy {
                path: suzatary_held::vault::folder().join(&name).expect("a path"),
                size: NOTICE.len() as u64,
                text: "Form W-2. SSN [redacted].".to_owned(),
            },
        },
    );
    let fakes = Arc::new(fakes);
    let running =
        common::Server::new(Arc::clone(&fakes), common::ada_deployment(), Vec::new()).start();
    let payload = exchange(&running.base, "send the W-2 to counsel");
    let [(_, false)] = proposal_answers(&payload).as_slice() else {
        panic!("one proposal: {payload}");
    };
    let [draft] = drafts(&fakes).try_into().expect("one draft");
    let [recorded] = draft.attachments.as_slice() else {
        panic!("one attachment: {draft:?}");
    };
    assert_eq!(recorded.name, "w2.pdf");
    assert_eq!(recorded.sha256, id);
    assert!(
        drive.calls().is_empty(),
        "the Drive was not read: {:?}",
        drive.calls()
    );

    let id = payload["id"].as_str().expect("an id").to_owned();
    let after = tap(&running.base, &id);
    assert_eq!(after["proposals"][0]["state"], "sent", "{after}");
    let parts = running.sent.parts();
    let [sent] = parts.as_slice() else {
        panic!("one send: {parts:?}");
    };
    let [part] = sent.as_slice() else {
        panic!("one attachment: {sent:?}");
    };
    assert_eq!(part.filename, "w2.pdf");
    assert_eq!(part.content, NOTICE);
    assert!(
        drive
            .calls()
            .iter()
            .any(|call| call.starts_with("filesystem download /my-files/Suzatary/Private/")),
        "{:?}",
        drive.calls()
    );
}

/// A file read into the conversation attaches from the copy kept then, and only a file this
/// conversation holds: the owner's Allow once is what lets it go on an email, and the send tap
/// sends exactly those bytes.
#[test]
fn a_file_read_here_attaches_from_its_kept_copy_and_nothing_else_does() {
    let id = suzatary_held::attachment::AttachmentId::of(NOTICE);
    let never_read = suzatary_held::attachment::AttachmentId::of(b"never read here");
    let fakes = Arc::new(
        Fakes::new("attaching-kept")
            .whois(common::FakeWhois::new().naming(common::v4(), ada()))
            .mailbox(mailbox().with_attachment_read(
                "notice@example.test",
                "notice.pdf",
                common::file_read(
                    &suzatary_held::held_value::HeldFile::Mail {
                        message: "notice@example.test".to_owned(),
                        name: "notice.pdf".to_owned(),
                    },
                    "notice.pdf",
                    "application/pdf",
                    NOTICE.to_vec(),
                    "",
                ),
            ))
            .model(FakeModel::saying_owned([
                r#"{"say": "Reading the notice.", "calls": [
                    {"verb": "attachments", "args": {"id": "notice@example.test", "name": "notice.pdf"}}
                ]}"#
                .to_owned(),
                proposing(&format!(r#"[{{"kept": "{never_read}"}}]"#)),
                proposing(&format!(r#"[{{"kept": "{id}"}}]"#)),
                r#"{"say": "Proposed."}"#.to_owned(),
            ])),
    );
    let running =
        common::Server::new(Arc::clone(&fakes), common::ada_deployment(), Vec::new()).start();
    let payload = exchange(&running.base, "send counsel the notice");
    let answers = proposal_answers(&payload);
    let [(refusal, true), (_, false)] = answers.as_slice() else {
        panic!("one refused, one proposed: {answers:?}");
    };
    assert!(
        refusal.contains("was read into this conversation"),
        "{refusal}"
    );
    let [draft] = drafts(&fakes).try_into().expect("one draft");
    let [recorded] = draft.attachments.as_slice() else {
        panic!("one attachment: {draft:?}");
    };
    assert_eq!(recorded.name, "notice.pdf");
    assert_eq!(recorded.source, AttachmentSource::Kept { id: id.clone() });
    assert_eq!(recorded.sha256, id);

    let conversation = payload["id"].as_str().expect("an id").to_owned();
    let mut tapped = common::act_card(
        &format!(
            "{}/api/secretary/conversations/{conversation}/proposals/0/tap",
            running.base
        ),
        &serde_json::json!({}),
    );
    assert_eq!(common::status(&tapped), 200);
    let after = common::body_json(&mut tapped);
    assert_eq!(after["proposals"][0]["state"], "sent", "{after}");
    let parts = running.sent.parts();
    let [sent] = parts.as_slice() else {
        panic!("one send: {parts:?}");
    };
    let [part] = sent.as_slice() else {
        panic!("one attachment: {sent:?}");
    };
    assert_eq!(part.filename, "notice.pdf");
    assert_eq!(part.content, NOTICE);
}
