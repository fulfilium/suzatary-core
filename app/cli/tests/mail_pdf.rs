//! An email as a file: the page the real typesetter makes of a stranger's words, and the way from
//! the verb to the file a trusted device opens.

use std::collections::BTreeSet;
use std::sync::Arc;

use proptest::prelude::*;
use suzatary_held::attachment::AttachmentId;
use suzatary_held::held_value::{Handle, HeldFile};
use suzatary_io_typeset::typeset::InProcess;
use suzatary_secretary::secretary::mail_page::MailPage;
use suzatary_todo::printing::Printed;
use suzatary_triage::mail::verbs::Message;

use crate::common::{self, FakeCorpus, FakeMailbox, FakeMessage, FakeModel, Fakes};
use crate::held::{answered, revealing};

const HASH: &str = "a1b2c3d4e5f60718";

/// Words that would run, draw, fetch or include something if the typesetter read them.
const HOSTILE: [&str; 14] = [
    "#panic(\"read\")",
    "#read(\"/state.json\")",
    "#include \"/etc/passwd\"",
    "#import \"@preview/cetz:0.3.0\": *",
    "#image(\"https://example.test/a.png\")",
    "#link(\"https://example.test\")[tap]",
    "https://example.test/pay",
    "$ sum_(i=0)^n i $",
    "*bold* _slanted_ `raw`",
    "= A heading",
    "- one -- two --- three ...",
    "\\ ~ @ref <label> // a comment /* another */",
    "\"it's\" 'quoted' ]]] })",
    "#set page(width: 1pt)",
];

fn message(headers: &[(&str, &str)], body: &str) -> Message {
    Message {
        id: "note@example.test".to_owned(),
        tags: Vec::new(),
        headers: headers
            .iter()
            .map(|&(name, value)| (name.to_owned(), value.to_owned()))
            .collect(),
        body: body.to_owned(),
        links: Vec::new(),
    }
}

fn printed(message: &Message, attachments: &[&str]) -> (Printed, BTreeSet<String>) {
    MailPage::of(message, attachments.iter().copied())
        .printed(&InProcess)
        .expect("a page")
}

fn read(pdf: &[u8]) -> String {
    suzatary_io_local::pdftotext::Pdftotext::new(".")
        .layer(pdf)
        .expect("a text layer")
        .text()
        .to_owned()
}

fn unspaced(text: &str) -> String {
    text.split_whitespace().collect()
}

/// Whether the file holds a link annotation, as the PDF writer prints one. An embedded font's name
/// starts with six letters of its content's hash, so it can start with `/URI`.
fn holds_a_link(pdf: &[u8]) -> bool {
    const LINK: &[u8] = b"/Subtype/Link";
    pdf.windows(LINK.len()).any(|bytes| bytes == LINK)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// The page says a stranger's words and does none of them, in a header, in the body and in an
    /// attachment's name alike, and holds nothing a tap would follow.
    #[test]
    fn a_strangers_words_are_printed_and_never_read(
        subject in prop::sample::select(&HOSTILE[..]),
        body in prop::collection::vec(prop::sample::select(&HOSTILE[..]), 1..8),
        attachment in prop::sample::select(&HOSTILE[..]),
    ) {
        let (page, undrawn) =
            printed(&message(&[("Subject", subject)], &body.join("\n")), &[attachment]);
        let said = unspaced(&read(&page.pdf));
        let expected = unspaced(&format!(
            "Subject {subject} {} Attachments, not included: {attachment}",
            body.join(" ")
        ));
        prop_assert_eq!(said, expected);
        prop_assert!(undrawn.is_empty());
        prop_assert!(!holds_a_link(&page.pdf));
    }
}

#[test]
fn a_page_names_the_letters_it_could_not_draw_and_counts_them_in_their_place() {
    let accents = "Zoë, Łukasz, Đặng, Ελένη, Юлия";
    let (page, undrawn) = printed(&message(&[("From", accents)], "نور\n日本 and é\n語"), &[]);
    assert_eq!(
        undrawn,
        BTreeSet::from(["日", "本", "語"].map(str::to_owned))
    );
    let said = read(&page.pdf);
    for words in [
        accents,
        "[2 characters not drawn] and é",
        "[1 character not drawn]",
    ] {
        assert!(said.contains(words), "{words} in {said}");
    }
}

/// A stranger can write a mark on one digit that no typeface holds.
#[test]
fn a_mark_that_cannot_be_drawn_takes_its_own_letter_alone() {
    let (page, undrawn) = printed(
        &message(
            &[],
            "Pay 1\u{670}00, not 100\u{301}, by 11 May\nfi\u{670} of 1",
        ),
        &[],
    );
    assert_eq!(
        undrawn,
        BTreeSet::from(["1\u{670}", "i\u{670}"].map(str::to_owned))
    );
    let said = read(&page.pdf);
    assert!(
        said.contains("Pay [1 character not drawn]00, not 10"),
        "{said}"
    );
    assert!(said.contains("by 11 May"), "{said}");
    assert!(said.contains("f[1 character not drawn] of 1"), "{said}");
}

#[test]
fn a_message_that_may_not_be_shown_is_not_printed_by_the_same_answer() {
    let fakes = Fakes::new("mail-pdf-unreadable");
    let asked = |verb: &str| {
        common::call_in(
            &fakes,
            &suzatary_base::conversation_id::DEFAULT,
            verb,
            serde_json::json!({ "id": HASH }),
        )
    };
    assert_eq!(
        format!("{:?}", asked("mail_pdf")),
        format!("{:?}", asked("show"))
    );
    assert!(fakes.files.kept.lock().expect("not poisoned").is_empty());
}

#[test]
fn an_email_becomes_a_file_the_owner_opens_in_the_conversation_that_made_it() {
    use base64::Engine as _;
    let fakes = Arc::new(
        Fakes::new("mail-pdf")
            .whois(common::FakeWhois::new().naming(common::v4(), common::ada()))
            .corpus(FakeCorpus::new().with(FakeMessage {
                hash: HASH.to_owned(),
                thread: "000000000000c3fc".to_owned(),
                sender: "Bo <bo@example.test>".to_owned(),
                subject: "The label: parcel 3/4".to_owned(),
                body: "Print this and tape it to the box.".to_owned(),
                timestamp: "2026-10-01T09:00:00+00:00".to_owned(),
            }))
            .mailbox(FakeMailbox::new().with_attachments(format!("id-{HASH}"), Vec::new()))
            .pdf_layer("Print this and tape it to the box.\u{c}")
            .model(FakeModel::saying_owned([
                serde_json::json!({"say": "Making it.", "calls": [
                    {"verb": "mail_pdf", "args": {"id": HASH}},
                ]})
                .to_string(),
                r#"{"say": "Here it is."}"#.to_owned(),
                r#"{"say": "Hello."}"#.to_owned(),
            ])),
    );
    let running =
        common::Server::new(Arc::clone(&fakes), common::ada_deployment(), Vec::new()).start();
    let made_in = common::opened(&running.base, "The parcel");
    common::said(&running.base, &made_in, "the label email as a PDF, please");
    let other = common::opened(&running.base, "Something else");
    common::said(&running.base, &other, "hello");

    let [pdf]: [Vec<u8>; 1] = fakes
        .files
        .kept
        .lock()
        .expect("not poisoned")
        .clone()
        .try_into()
        .expect("one file is kept");
    assert!(read(&pdf).contains("Print this and tape it to the box."));

    let handle = Handle::File(HeldFile::Kept {
        id: AttachmentId::of(&pdf),
    });
    let opening = |conversation: &str| {
        answered(common::get_signed(
            &revealing(
                &format!("{}/api/held/reveal", running.base),
                &serde_json::json!({ "handle": handle.print(), "conversation": conversation }),
            ),
            &common::phone(),
        ))
    };
    let (status, text) = opening(&made_in);
    assert_eq!(status, 200, "{text}");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&text).expect("JSON"),
        serde_json::json!({
            "type": "File",
            "name": "The label parcel 3 4.pdf",
            "media": "application/pdf",
            "bytes": base64::engine::general_purpose::STANDARD.encode(&pdf),
        })
    );
    assert_eq!(opening(&other).0, 403);
}
