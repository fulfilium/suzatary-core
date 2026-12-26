//! The secretary over a real server, with a scripted model and a recording transport.
//!
//! `v4` resolves to the writer `ada@example.com` and `v6` to the viewer `guest@example.com`.

use crate::common;
use common::scene::{Live, Reply, Want, World, check, has, is, lacks};
use suzatary_inbox::secretary::slot_consent::SlotConsent;

use std::sync::Arc;

use common::{FakeModel, SettingsFixture};
use serde_json::{Value, json};

const MAIL: &str = "mail:a1b2c3d4e5f6";

/// The first bytes of a JPEG, which is all the sniff reads.
const JPEG: [u8; 4] = [0xFF, 0xD8, 0xFF, 0xE0];

/// Where `bytes` are put, and kept private in the Drive under `private` where it is named.
fn uploads_path(bytes: &[u8], private: Option<&str>) -> String {
    let id = suzatary_held::attachment::AttachmentId::of(bytes);
    match private {
        None => format!("/api/uploads/{id}"),
        Some(name) => format!("/api/uploads/{id}?private={name}"),
    }
}

fn says(text: &str) -> String {
    json!({ "say": text }).to_string()
}

fn call(text: &str, verb: &str, args: &Value) -> String {
    json!({ "say": text, "calls": [{ "verb": verb, "args": args }] }).to_string()
}

/// A `propose_email` call: counsel's deed documents, with `over` replacing any field.
fn email(text: &str, over: &Value) -> String {
    let mut args = json!({
        "account": "her@example.invalid", "to": "counsel@example.test",
        "subject": "The deed documents", "body": "Sending the documents today.",
        "why": "Counsel asked for the exhibits.", "sources": MAIL,
    });
    args.as_object_mut()
        .expect("an object")
        .extend(over.as_object().expect("an object").clone());
    call(text, "propose_email", &args)
}

fn model(replies: impl IntoIterator<Item = String>) -> FakeModel {
    FakeModel::saying_owned(replies)
}

fn script() -> FakeModel {
    model([
        email(
            "Here is the reply I would send.",
            &json!({
                "to": "counsel@example.test, paralegal@example.test", "cc": "me@example.test",
                "body": "Sending the documents today, the last one is scanned.",
                "why": "Counsel asked for the two remaining exhibits and the last scan finished today.",
                "sources": "mail:a1b2c3d4e5f6, todo:life/permitfiling",
            }),
        ),
        says("Proposed. Tap it when the wording is right."),
        says("Understood, Mira it is."),
    ])
}

fn auth_script(account: &str) -> FakeModel {
    let args = json!({"act": "auth", "account": account,
        "why": "the sync has failed for want of a grant since Friday",
        "sources": "briefing:2026-09-13"});
    model([
        call("Here is the sign-in.", "propose_act", &args),
        says("Proposed. Tap it to sign in."),
        says("Understood."),
    ])
}

/// Ada, a viewer, and `model` answering.
fn world(tag: &str, model: FakeModel) -> World {
    World::ada(tag).guest().model(model)
}

/// A conversation in which the person says `said` and the secretary proposes: its id and payload.
fn exchange(live: &Live, said: &str) -> (String, Value) {
    let id = common::opened(&live.base, "A morning");
    let _ = common::say(&live.base, &id, said);
    let payload = common::settled(&live.base, &id);
    assert!(
        !payload["proposals"]
            .as_array()
            .expect("proposals")
            .is_empty(),
        "the exchange proposed nothing: {payload:?}"
    );
    (id, payload)
}

/// A fresh conversation in which the person says `said`, answered.
fn asked(live: &Live, said: &str) -> Value {
    let id = common::opened(&live.base, "A morning");
    common::said(&live.base, &id, said)
}

fn tap_with(live: &Live, id: &str, body: &Value) -> Reply {
    live.proposal("tap", id, 0, "tap", body)
}

fn tap(live: &Live, id: &str) -> Reply {
    tap_with(live, id, &json!({}))
}

fn dismiss(live: &Live, id: &str, reason: &str) -> Reply {
    live.proposal("dismiss", id, 0, "dismiss", &json!({ "reason": reason }))
}

fn proposals(payload: &Value) -> &Vec<Value> {
    payload["proposals"].as_array().expect("proposals")
}

fn turns(payload: &Value) -> &Vec<Value> {
    payload["turns"].as_array().expect("turns")
}

/// Whether the transcript holds a verb's turn that `outcome` and whose text holds each of `texts`.
fn verb_turn(payload: &Value, verb: &str, outcome: &str, texts: &[&str]) -> bool {
    turns(payload).iter().any(|turn| {
        turn["who"] == "verb"
            && turn["verb"] == verb
            && turn["outcome"]["is"] == outcome
            && texts
                .iter()
                .all(|text| turn["text"].as_str().unwrap_or_default().contains(text))
    })
}

/// The conversation once its last turn is the model's: a tap's or a dismissal's round answered.
fn heard(base: &str, id: &str) -> Value {
    (0..400)
        .find_map(|_| {
            let payload = common::reading(base, id, &[]);
            if turns(&payload)
                .last()
                .is_some_and(|turn| turn["who"] == "model")
            {
                Some(payload)
            } else {
                std::thread::sleep(std::time::Duration::from_millis(50));
                None
            }
        })
        .expect("the act started a round and the model answered it")
}

/// A question is its line: posting the same bytes again after its answer was lost is the line
/// already standing, and the same words asked later, having seen it, are a new line.
#[test]
fn a_question_asked_twice_is_asked_once() {
    let live = world("secretary-asked-once", model([says("one"), says("two")])).start();
    let base = &live.base;
    let id = common::opened(base, "asked once");
    let first = common::sealed(base, &id, &common::question(base, "yes", vec![], vec![]));
    let _ = common::post_lines(base, &first.body);
    assert_eq!(
        common::settled(base, &id)["total"],
        2,
        "the question and its answer"
    );
    let again = common::post_lines(base, &first.body);
    assert!(
        again["already"]
            .as_array()
            .is_some_and(|already| already.iter().any(|n| *n == first.name.to_hex())),
        "the same bytes are that line: {again}"
    );
    assert_eq!(common::settled(base, &id)["total"], 2);
    let _ = common::say(base, &id, "yes");
    assert_eq!(
        common::settled(base, &id)["total"],
        4,
        "having seen it, the same words are a new question"
    );
}

/// A tab's second question keeps its words once the first is answered: the box reads each turn
/// with the key posted beside it, however soon after an answer it comes.
#[test]
fn a_second_question_keeps_its_words() {
    let live = world(
        "secretary-second-question",
        model([says("one"), says("two")]),
    )
    .start();
    let base = &live.base;
    let id = common::opened(base, "second question");
    let _ = common::say(base, &id, "the first question");
    assert_eq!(common::settled(base, &id)["total"], 2);
    let _ = common::say(base, &id, "the second question");
    let payload = common::settled(base, &id);
    assert_eq!(payload["total"], 4);
    let said: Vec<&str> = turns(&payload)
        .iter()
        .filter(|turn| turn["who"] == "person")
        .filter_map(|turn| turn["text"].as_str())
        .collect();
    assert_eq!(
        said,
        ["the first question", "the second question"],
        "{payload}"
    );
}

#[test]
fn an_exchange_stores_a_proposal_with_the_exact_message() {
    let live = world("secretary-exchange", script()).start();
    let (id, payload) = exchange(&live, "propose the harrow reply");
    assert_eq!(
        turns(&payload)[0]["who"],
        "person",
        "the person's turn is first and is what the model was asked"
    );
    assert!(
        verb_turn(&payload, "propose_email", "answered", &[]),
        "the verb ran and its answer is a turn: {:?}",
        turns(&payload)
    );
    assert_eq!(proposals(&payload).len(), 1);
    // The comma-separated list becomes recipients, trimmed; the sources reach the wire in their
    // text form, which the page parses, the round the card was asked in first.
    let sources = json!([format!("round:{id}/0"), MAIL, "todo:life/permitfiling"]);
    check(
        "exchange",
        &payload,
        &[
            ("/proposals/0/state", is("standing")),
            ("/proposals/0/act/kind", is("email")),
            ("/proposals/0/act/account", is("her@example.invalid")),
            (
                "/proposals/0/act/to",
                is(json!(["counsel@example.test", "paralegal@example.test"])),
            ),
            ("/proposals/0/act/cc", is(json!(["me@example.test"]))),
            ("/proposals/0/act/subject", is("The deed documents")),
            (
                "/proposals/0/act/body",
                is("Sending the documents today, the last one is scanned."),
            ),
            (
                "/proposals/0/why",
                is(
                    "Counsel asked for the two remaining exhibits and the last scan finished today.",
                ),
            ),
            ("/proposals/0/sources", is(sources)),
        ],
    );
}

#[test]
fn a_proposal_without_a_why_or_a_source_is_refused_to_the_model() {
    let groundless = email(
        "Here it is.",
        &json!({"why": "Because it seemed right.", "sources": "", "body": "Sending the documents today."}),
    );
    let live = world(
        "secretary-groundless",
        model([groundless, says("I could not name what this rests on.")]),
    )
    .start();
    let payload = asked(&live, "propose the harrow reply");
    assert!(
        proposals(&payload).is_empty(),
        "nothing was stored: {payload:?}"
    );
    assert!(
        verb_turn(
            &payload,
            "propose_email",
            "refused",
            &["at least one thing this rests on"]
        ),
        "the model is told what it left out: {:?}",
        turns(&payload)
    );
    assert!(live.sent.sent().is_empty());
}

fn declared_secret() -> suzatary_connect::settings::Settables {
    suzatary_connect::settings::Settables::derive(
        suzatary_io_model::model::TOKEN,
        None,
        &[suzatary_services::plugin::Manifest::of_nothing(
            "fcm",
            &["PLUGIN_FCM_GOOGLE"],
        )],
    )
}

fn secret_call(name: &str, why: &str) -> String {
    let args =
        json!({"act": "secret", "name": name, "why": why, "sources": "todo:life/permitfiling"});
    call("I will ask.", "propose_act", &args)
}

/// A world whose one declared secret is `PLUGIN_FCM_GOOGLE`, and the recorder that holds what is set.
fn secret_world(tag: &str, model: FakeModel) -> (World, Arc<common::SecretRecorder>) {
    let recorder = Arc::new(common::SecretRecorder::new());
    let writer = Arc::clone(&recorder);
    let world = world(tag, model).served(move |server| {
        server
            .settings(SettingsFixture::with_writer(writer as _))
            .settings_names(declared_secret())
    });
    (world, recorder)
}

fn topic_model() -> FakeModel {
    model([
        secret_call(
            "PLUGIN_FCM_GOOGLE",
            "Notifications have been failing for want of a topic.",
        ),
        says("Proposed. Tap it and type the key."),
    ])
}

#[test]
fn a_tap_with_a_value_stores_it_and_never_echoes_it() {
    let (world, recorder) = secret_world("secretary-secret-good", topic_model());
    let live = world.start();
    let (id, payload) = exchange(&live, "the notifications topic is missing");
    check(
        "exchange",
        &payload,
        &[
            ("/proposals/0/act/kind", is("secret")),
            (
                "/proposals/0/act/label",
                is("a credential of the fcm plugin"),
            ),
            ("/proposals/0/act", lacks("PLUGIN_FCM_GOOGLE")),
        ],
    );
    let distinctive = "sk-do-not-leak-the-topic";
    tap_with(&live, &id, &json!({ "value": distinctive })).expect(
        200,
        &[
            ("/proposals/0/state", is("acted")),
            (
                "/proposals/0/outcome",
                is("stored a credential of the fcm plugin"),
            ),
            ("", lacks(distinctive)),
        ],
    );
    assert_eq!(
        recorder.calls(),
        vec![("PLUGIN_FCM_GOOGLE".to_owned(), distinctive.to_owned())]
    );
    a_sealed_value_dies_with_its_card_key(&live, &id, distinctive);
}

/// The tap the inbox keeps holds the value only sealed, the card's key is gone once the card
/// settles, and a settled card gets no new key, so the value opens for no one.
fn a_sealed_value_dies_with_its_card_key(live: &Live, id: &str, value: &str) {
    let keys = live.fakes.root.join("secretary-card-keys");
    let held = || std::fs::read_dir(&keys).map_or(0, Iterator::count);
    let began = std::time::Instant::now();
    while held() > 0 {
        assert!(
            began.elapsed() < std::time::Duration::from_secs(15),
            "the card's key outlives the card"
        );
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let mut stored_tap = false;
    let mut files = vec![live.fakes.root.clone()];
    while let Some(path) = files.pop() {
        if path.is_dir() {
            files.extend(
                std::fs::read_dir(&path)
                    .expect("a directory")
                    .flatten()
                    .map(|e| e.path()),
            );
            continue;
        }
        let bytes = std::fs::read(&path).unwrap_or_default();
        let holds = |text: &str| bytes.windows(text.len()).any(|w| w == text.as_bytes());
        assert!(
            !holds(value),
            "{} holds the value in the clear",
            path.display()
        );
        stored_tap |= holds("TappedValue");
    }
    assert!(stored_tap, "the sealed tap is kept in the inbox");
    let asked = common::get(&format!(
        "{}/api/secretary/conversations/{id}/proposals/0/key",
        live.base
    ));
    assert_ne!(
        common::status(&asked),
        200,
        "a settled card is given no key"
    );
    assert_eq!(held(), 0, "asking for a settled card's key draws none");
}

#[test]
fn a_tap_with_no_value_is_refused_and_the_store_is_never_asked() {
    let (world, recorder) = secret_world("secretary-secret-no-value", topic_model());
    let live = world.start();
    let (id, _) = exchange(&live, "the notifications topic is missing");
    // The card fails, and its outcome names the missing field.
    tap(&live, &id).expect(
        200,
        &[
            ("/proposals/0/state", is("failed")),
            ("/proposals/0/outcome", has("value")),
        ],
    );
    assert!(recorder.calls().is_empty());
}

#[test]
fn a_value_on_an_auth_act_is_refused_and_the_performer_never_runs() {
    let args = json!({"act": "auth", "account": "her@example.invalid",
        "why": "The Microsoft sync has been failing for want of a grant.",
        "sources": "todo:life/permitfiling"});
    let live = world(
        "secretary-secret-smuggled",
        model([
            call("I will ask him to authorise it.", "propose_act", &args),
            says("Proposed. Tap it and the sign-in code will land here."),
        ]),
    )
    .faked(|fakes| {
        fakes.mailbox(
            common::FakeMailbox::new().with_accounts(vec!["her@example.invalid".to_owned()]),
        )
    })
    .start();
    let (id, _) = exchange(&live, "the Microsoft sync needs a grant");
    // A value belongs only to a card that takes one.
    tap_with(&live, &id, &json!({"value": "should-never-reach-anything"}))
        .expect(409, &[("", has("takes no value"))]);
    assert!(
        live.acts.begun().is_empty(),
        "a smuggled value must not start the flow: {:?}",
        live.acts.begun()
    );
}

#[test]
fn an_undeclared_secret_name_is_refused_and_nothing_is_stored() {
    let (world, recorder) = secret_world(
        "secretary-secret-undeclared",
        model([
            secret_call("GITHUB_PAT", "Testing an undeclared name."),
            says("That name is not declared."),
        ]),
    );
    let payload = asked(&world.start(), "set GITHUB_PAT");
    assert!(
        proposals(&payload).is_empty(),
        "nothing was stored: {payload:?}"
    );
    assert!(
        verb_turn(&payload, "propose_act", "refused", &["declared"]),
        "the model is told the name is not declared, never the list's members: {:?}",
        turns(&payload)
    );
    assert!(recorder.calls().is_empty());
}

#[test]
fn the_standing_proposal_row_carries_no_value_field() {
    let (world, _) = secret_world("secretary-secret-no-value-field", topic_model());
    let (_, payload) = exchange(&world.start(), "the notifications topic is missing");
    check(
        "exchange",
        &payload,
        &[
            ("/proposals/0/value", Want::Absent),
            ("/proposals/0/act/value", Want::Absent),
        ],
    );
}

#[test]
fn a_dismissal_answers_a_proposal_and_the_transcript_says_so() {
    let live = world("secretary-dismiss", script()).start();
    let (id, _) = exchange(&live, "propose the harrow reply");
    let reason = "wrong person, this goes to Mira";
    dismiss(&live, &id, reason).expect(
        200,
        &[
            ("/proposals/0/state", is("dismissed")),
            ("/proposals/0/outcome", is(reason)),
        ],
    );
    // The act is written after the response that settles the card, so it is waited for.
    let act = (0..400)
        .find_map(|_| {
            let now = common::reading(&live.base, &id, &[]);
            let found = turns(&now)
                .iter()
                .find(|turn| turn["who"] == "act")
                .cloned();
            if found.is_none() {
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
            found
        })
        .expect("the dismissal is a turn");
    check(
        "the act turn",
        &act,
        &[
            ("/who", is("act")),
            (
                "/text",
                is("Ada dismissed it: wrong person, this goes to Mira"),
            ),
            ("/references", is(json!([format!("proposal:{id}/0")]))),
        ],
    );
    assert!(live.sent.sent().is_empty(), "a dismissal sends nothing");

    let heard = heard(&live.base, &id);
    let turns = turns(&heard);
    assert_eq!(
        turns.last().expect("a last turn")["text"],
        "Understood, Mira it is."
    );
    // The round loads what the act pointed at, so the act is the last act turn, not the prior one.
    let act_at = turns.iter().rposition(|turn| turn["who"] == "act");
    assert!(act_at.is_some_and(|at| at < turns.len() - 1), "{turns:?}");
}

/// Nobody asked anything when a card was dismissed, so a model with nothing to say draws no turn
/// that says "Ask again"; the next question is answered as ever.
#[test]
fn a_dismissal_the_model_answers_with_nothing_draws_no_ask_again_turn() {
    let reply = email("Here is the reply I would send.", &json!({}));
    let live = world(
        "secretary-dismiss-silent",
        model([reply, says("Proposed."), says("  "), says("Here.")]),
    )
    .start();
    let (id, _) = exchange(&live, "propose the harrow reply");
    dismiss(&live, &id, "not now").expect(200, &[("/proposals/0/state", is("dismissed"))]);
    // A turn said before the model is asked joins the round, so the question waits for the ask that
    // answers the dismissal: the third, after the exchange's two.
    let asks = || live.fakes.model.asked().len();
    assert!(
        (0..400).any(|_| {
            std::thread::sleep(std::time::Duration::from_millis(25));
            asks() == 3
        }),
        "the dismissal started a round: {} asks",
        asks()
    );
    let _ = common::say(&live.base, &id, "anything else?");
    let payload = (0..400)
        .find_map(|_| {
            let now = common::reading(&live.base, &id, &[]);
            let answered = turns(&now)
                .iter()
                .any(|turn| turn["who"] == "model" && turn["text"] == "Here.");
            if !answered {
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            answered.then_some(now)
        })
        .expect("the question was answered");
    let told = common::told(&payload);
    assert!(
        !told.contains("Ask again") && !told.contains("nothing to say"),
        "{told}"
    );
}

#[test]
fn a_tap_performs_the_stored_message() {
    let live = world("secretary-tap", script()).start();
    let (id, _) = exchange(&live, "propose the harrow reply");
    assert!(live.sent.sent().is_empty(), "proposing sends nothing");
    tap(&live, &id).expect(200, &[("/proposals/0/state", is("sent"))]);
    let sent = live.sent.sent();
    assert_eq!(sent.len(), 1, "exactly one message went");
    assert_eq!(sent[0].subject, "The deed documents");
    assert_eq!(
        sent[0].to,
        ["counsel@example.test", "paralegal@example.test"]
    );
    assert_eq!(
        sent[0].body, "Sending the documents today, the last one is scanned.",
        "the bytes sent are the bytes shown"
    );
    // An index nothing proposed is a 404, not a 500 and not a second send.
    live.proposal("tap nowhere", &id, 7, "tap", &json!({}))
        .expect(404, &[]);
}

#[test]
fn a_tap_with_no_note_asks_the_model_nothing() {
    let live = world("secretary-tap-no-round", script())
        .served(|server| server.idle(std::time::Duration::from_millis(50)))
        .start();
    let (id, _) = exchange(&live, "propose the harrow reply");
    let conversation =
        suzatary_base::conversation_id::ConversationId::new(id.clone()).expect("a slug");
    common::worker_gone(&live.workers, &conversation);
    let before = turns(&common::settled(&live.base, &id)).len();

    tap(&live, &id).expect(200, &[]);
    assert_eq!(live.sent.sent().len(), 1);
    common::worker_gone(&live.workers, &conversation);
    let quiet = common::settled(&live.base, &id);
    assert_eq!(turns(&quiet).len(), before, "no round ran: {quiet:?}");

    let after = common::said(&live.base, &id, "send it to Mira too");
    let turns = turns(&after);
    assert_eq!(
        turns.len(),
        before + 2,
        "a question and its answer: {turns:?}"
    );
    assert_eq!(turns[before + 1]["text"], "Understood, Mira it is.");
}

#[test]
fn a_tap_with_a_note_appends_an_act_turn_and_wakes_the_secretary() {
    let live = world("secretary-tap-note", script()).start();
    let (id, _) = exchange(&live, "propose the harrow reply");
    let note = "go ahead, but cc me on the reply next time";
    tap_with(&live, &id, &json!({ "note": note })).expect(200, &[]);
    assert_eq!(
        live.sent.sent().len(),
        1,
        "the tap still sends what it stored"
    );

    let heard = heard(&live.base, &id);
    let act = turns(&heard).iter().rev().find(|turn| turn["who"] == "act");
    check(
        "the tap's act turn",
        act.expect("the tap's act turn"),
        &[
            ("/text", is(format!("Ada tapped it: {note}"))),
            ("/references", is(json!([format!("proposal:{id}/0")]))),
        ],
    );
}

fn changes(say: &str, acts: &Value, why: &str) -> String {
    let args =
        json!({"chain": "life", "acts": acts, "why": why, "sources": "todo:life/permitfiling"});
    call(say, "propose_changes", &args)
}

#[test]
fn a_changeset_add_and_complete_land_together_on_tap() {
    let acts = json!([
        {"act": "add", "todo": "secretarychangetest", "body": "A changeset test todo",
         "rationale": "testing the tap", "priority": "50%"},
        {"act": "complete", "todo": "secretarychangetest", "note": "done, testing"},
    ]);
    let live = world(
        "secretary-changeset-tap",
        model([
            changes(
                "I will propose adding and closing it.",
                &acts,
                "Testing that a changeset's acts land together.",
            ),
            says("Proposed. Tap it when ready."),
        ]),
    )
    .start();
    let (id, payload) = exchange(&live, "add and close the changeset test todo");
    check(
        "exchange",
        &payload,
        &[
            ("/proposals/0/state", is("standing")),
            ("/proposals/0/act/kind", is("changes")),
            ("/proposals/0/act/chain", is("life")),
            ("/proposals/0/act/problem", is("")),
        ],
    );
    let rows = &payload["proposals"][0]["act"]["changes"];
    assert_eq!(
        rows.as_array().map(Vec::len),
        Some(2),
        "an add and a complete: {rows:?}"
    );

    tap(&live, &id).expect(200, &[("/proposals/0/state", is("applied"))]);
    assert!(live.sent.sent().is_empty(), "a changeset never sends mail");

    let todo = live
        .get("todo", "/api/todo/secretarychangetest")
        .expect(200, &[]);
    let kinds: Vec<&str> = todo.body["stream"]
        .as_array()
        .expect("a stream")
        .iter()
        .map(|line| line["kind"].as_str().unwrap_or_default())
        .collect();
    // An `add` is one `Authored` and nothing else; nothing in this application writes `Created`.
    // The completion rests on the content record its writer saw, so the stream orders them.
    assert_eq!(
        kinds,
        ["Authored", "Completed"],
        "the add's content record and the completion, in order: {kinds:?}"
    );
}

#[test]
fn a_changeset_with_one_bad_act_stores_and_appends_nothing() {
    let acts = json!([
        {"act": "add", "todo": "secretarychangetest2", "body": "Should never land",
         "rationale": "testing atomicity", "priority": "50%"},
        {"act": "add", "todo": "secretarychangetest2", "body": "Already added by act 1",
         "rationale": "testing atomicity", "priority": "40%"},
    ]);
    let live = world(
        "secretary-changeset-bad-act",
        model([
            changes(
                "I will propose two adds.",
                &acts,
                "Testing that a bad act refuses the whole changeset.",
            ),
            says("That did not work."),
        ]),
    )
    .start();
    let payload = asked(&live, "add secretarychangetest2, twice");
    assert!(
        proposals(&payload).is_empty(),
        "a changeset with a bad act is never stored: {payload:?}"
    );
    assert!(
        verb_turn(
            &payload,
            "propose_changes",
            "refused",
            &["Step 2", "secretarychangetest2"]
        ),
        "the model is told which act, and why: {:?}",
        turns(&payload)
    );
    assert!(live.sent.sent().is_empty());
    live.get("todo", "/api/todo/secretarychangetest2")
        .expect(404, &[]);
}

/// A viewer may read the conversations and answer no proposal.
#[test]
fn a_viewer_answers_no_proposal() {
    if !common::has_ipv6_loopback("a_viewer_answers_no_proposal") {
        return;
    }
    let viewer = world("secretary-viewer", script())
        .served(common::Server::v6)
        .start();
    viewer
        .get(
            "a viewer may see what has been asked",
            "/api/stores/lines/skeleton",
        )
        .expect(200, &[]);
    tap_is_refused("a viewer", &viewer);
}

/// The box's own shell, which resolves to no peer, answers no proposal.
#[test]
fn the_boxs_own_shell_answers_no_proposal() {
    // Exempt, so the request arrives as the box's own shell rather than as a named peer.
    let shell = World::ada("secretary-loopback")
        .model(script())
        .this_box(common::loopback_is_this_box())
        .start();
    tap_is_refused("this box's own shell", &shell);
}

fn tap_is_refused(who: &str, live: &Live) {
    live.post(
        &format!("{who}: tap"),
        "/api/stores/inbox/objects",
        &json!({ "objects": [], "since": "", "keys": {} }),
    )
    .expect(403, &[]);
}

#[test]
fn a_turn_carries_what_it_points_at_and_the_box_loads_it() {
    let live = world("secretary-references", script()).start();
    let id = common::opened(&live.base, "A morning");
    let reference = vec!["todo:life/permitfiling".parse().expect("a reference")];
    let _ = common::say_with(
        &live.base,
        &id,
        "is this still worth doing?",
        reference,
        vec![],
    );
    let payload = common::settled(&live.base, &id);

    assert_eq!(turns(&payload)[0]["who"], "person");
    assert_eq!(
        turns(&payload)[0]["references"],
        json!(["todo:life/permitfiling"]),
        "the chip is stored on the turn it was attached to"
    );
    assert!(
        verb_turn(
            &payload,
            "reference",
            "answered",
            &["todo:life/permitfiling"]
        ),
        "the box looked it up and filed the answer as a turn: {:?}",
        turns(&payload)
    );
}

#[test]
fn the_two_refusals_a_question_can_earn() {
    let live = world("secretary-refusals", script()).start();
    let base = &live.base;
    let id = common::opened(base, "A morning");
    let blank = common::sealed(base, &id, &common::question(base, "   ", vec![], vec![]));
    assert_eq!(common::refused_line(base, &blank), "say something");
    let nowhere = common::sealed(
        base,
        "nosuchthing",
        &common::question(base, "hello", vec![], vec![]),
    );
    assert!(common::refused_line(base, &nowhere).contains("no conversation nosuchthing"));

    let path = format!(
        "/api/secretary/conversations/..%2Fetc/blocks/{}",
        "0".repeat(64)
    );
    let status = live.get("traversal", &path).status;
    assert!(
        matches!(status, 400 | 404),
        "a path-shaped id must not read a file"
    );
}

#[test]
fn a_broken_answer_is_its_source_block_by_block() {
    let broken = model([says(common::BREAKS_THE_COMPILE)]);
    let live = World::ada("secretary-render-broken").model(broken).start();
    let payload = asked(&live, "say something broken");
    let answer = turns(&payload).iter().find(|turn| turn["who"] == "model");
    let answer = answer.expect("the model answered a turn");
    assert!(
        answer["blocks"]
            .as_array()
            .expect("blocks")
            .iter()
            .all(|block| block["drawing"]["is"] == "source"),
        "typst refuses this text, so every block is its source: {answer:?}"
    );
}

mod default_conversation {
    use suzatary_base::conversation_id::DEFAULT;
    use suzatary_lines::secretary::conversations::read_or_open_default;
    use suzatary_secretary::secretary::converse;

    use super::common;
    use common::ada;

    /// The brief's own question, answered in conversation `id`.
    fn briefed(
        fakes: &common::Fakes,
        id: &suzatary_base::conversation_id::ConversationId,
    ) -> usize {
        let deployment = common::deployment([ada()], [(ada(), common::actor("ada"))]);
        let saying = suzatary_secretary::secretary::Saying {
            text: "What changed since the last briefing?",
            references: &[],
            by: suzatary_secretary::secretary::Asker::Box(
                suzatary_inbox::secretary::own_round::OwnRound::Brief,
            ),
        };
        let settables = suzatary_connect::settings::Settables::default();
        let answered = converse(
            &fakes.secretary(),
            &deployment,
            &settables,
            &[],
            id,
            saying,
            "system prompt",
        )
        .expect("the scripted model answers")
        .expect("a round ran");
        answered.stored.turns.len()
    }

    fn fakes(tag: &str) -> common::Fakes {
        common::Fakes::new(tag).model(super::model([super::says(
            "Nothing urgent since yesterday.",
        )]))
    }

    #[test]
    fn brief_lands_in_the_default_conversation_opening_it_first() {
        let fakes = fakes("brief-default");
        let open = || {
            read_or_open_default(
                fakes.conversations.conversations(),
                &fakes.model,
                &DEFAULT,
                common::now(),
            )
        };
        let opened = open().expect("opens lazily");
        assert_eq!(opened.title.get().map(String::as_str), Some("Secretary"));
        assert!(opened.turns.is_empty());

        let landed = briefed(&fakes, &DEFAULT);
        assert!(
            landed > 0,
            "the brief's own turn and the model's answer both landed"
        );

        let again = open().expect("reads what is there");
        assert_eq!(again.title.get().map(String::as_str), Some("Secretary"));
        assert_eq!(
            again.opened, opened.opened,
            "the same conversation, opened once"
        );
        assert_eq!(
            again.turns.len(),
            landed,
            "the morning's turns are still there, and reading again adds none"
        );
    }

    #[test]
    fn new_begins_a_conversation_of_its_own_and_never_touches_the_default() {
        let fakes = fakes("brief-new");
        let (id, _) = suzatary_lines::secretary::conversations::begin(
            fakes.conversations.conversations(),
            &fakes.model,
            "Morning",
            suzatary_conversations::secretary::store::Kind::Topic,
            common::now(),
        )
        .expect("begins a fresh conversation");
        assert_ne!(id.as_str(), DEFAULT.as_str(), "its own id, not the default");
        assert!(briefed(&fakes, &id) > 0);
        let missing = suzatary_lines::secretary::transcript::lines(
            fakes.conversations.conversations(),
            &DEFAULT,
        );
        assert!(
            missing.is_err(),
            "a --new brief must never open the default conversation"
        );
    }
}

/// A tap on an act runs the performer once with the tap as consent; a second tap is refused.
#[test]
fn a_tap_on_an_act_begins_it_once_and_records_what_the_performer_said() {
    use suzatary_inbox::secretary::acts::Act;

    let live = world("secretary-act-tap", auth_script("ada@example.com"))
        .faked(|fakes| fakes.mailbox(holding("ada@example.com")))
        .start();
    let (id, _) = exchange(&live, "sign in again");
    assert!(live.acts.begun().is_empty(), "proposing performs nothing");

    tap(&live, &id).expect(200, &[("/proposals/0/state", is("started"))]);
    let account =
        suzatary_mail::mail::address::EmailAddress::new("ada@example.com").expect("an address");
    let consent = Act::Consent(SlotConsent {
        slot: suzatary_mail::mail::slot::Slot::Imap,
        account,
    });
    assert_eq!(
        live.acts.begun(),
        [(id, 0, consent)],
        "exactly one act was begun"
    );
    assert!(live.sent.sent().is_empty(), "an act sends no mail");
}

fn holding(account: &str) -> common::FakeMailbox {
    common::FakeMailbox::new().with_accounts(vec![account.to_owned()])
}

/// A world whose taps run the real acts against the scripted sign-in service `oauth`.
fn acting(tag: &str, account: &str, oauth: common::ScriptedOauth) -> Live {
    world(&format!("secretary-{tag}"), auth_script(account))
        .faked(|fakes| fakes.mailbox(holding(account)))
        .served_over(move |fakes, server| {
            server.real_acts("her@study.test", common::again(&fakes.conversations), oauth)
        })
        .start()
}

#[test]
fn a_tap_on_a_real_act_announces_the_code_and_then_the_grant() {
    // One pending poll a second apart before the grant, so the tap's own answer is read while
    // the flow still runs, however long that read takes.
    let oauth = common::ScriptedOauth::new(vec![
        Ok(common::answered(common::ScriptedOauth::device_code(
            "ABCD-EFGH",
            1,
            900,
        ))),
        Ok(common::answered(json!({"error": "authorization_pending"}))),
        Ok(common::answered(common::ScriptedOauth::granted(
            "refresh-from-the-act",
        ))),
    ]);
    let live = acting("real-act", "her@study.test", oauth);
    let (id, _) = exchange(&live, "sign in again");
    let after = tap(&live, &id).expect(200, &[("/proposals/0/state", is("started"))]);

    let sent = turns(&after.body);
    // The box relays the sign-in, not the owner; only `message`, `verification_uri`, `user_code`
    // and the expiry may reach a turn.
    check(
        "the announced turn",
        sent.last().expect("at least the announced turn"),
        &[
            ("/who", is("box")),
            ("/text", has("ABCD-EFGH")),
            ("/text", has("https://microsoft.com/devicelogin")),
            ("/text", has("her@study.test")),
            ("/text", lacks("the-secret-code-for-ABCD-EFGH")),
        ],
    );

    let before = act_turns(sent);
    let acted = common::poll_conversation(&live.base, &id, |body| {
        body["proposals"][0]["state"] == "acted" && act_turns(turns(body)) > before
    });
    check(
        "the grant",
        &acted,
        &[("/proposals/0/outcome", has("her@study.test"))],
    );
    assert_eq!(act_turns(turns(&acted)), before + 1);
    assert!(
        last_act(turns(&acted)).contains("her@study.test"),
        "{acted}"
    );
}

/// How many of the box's lines a transcript holds, since a tap's round may add a model turn too.
fn act_turns(turns: &[Value]) -> usize {
    turns.iter().filter(|turn| turn["who"] == "box").count()
}

fn last_act(turns: &[Value]) -> &str {
    turns
        .iter()
        .rev()
        .find(|turn| turn["who"] == "box")
        .and_then(|turn| turn["text"].as_str())
        .expect("a final act turn with text")
}

#[test]
fn a_real_act_for_an_account_not_on_the_roster_fails_and_asks_the_transport_nothing() {
    let live = acting(
        "real-act-unknown",
        "nope@elsewhere.test",
        common::ScriptedOauth::new(vec![]),
    );
    let (id, _) = exchange(&live, "sign in again");
    // The transport must never have been asked.
    tap(&live, &id).expect(
        200,
        &[
            ("/proposals/0/state", is("failed")),
            ("/proposals/0/outcome", has("nope@elsewhere.test")),
            ("/proposals/0/outcome", lacks("ran out of answers")),
        ],
    );
}

#[test]
fn revises_leaves_exactly_one_waiting() {
    let corrected = json!({"subject": "The deed documents, corrected",
        "body": "Sending the documents today, corrected subject.",
        "why": "The first draft had the wrong subject line.", "revises": 0});
    let live = world(
        "secretary-decision-revises",
        model([
            email("First draft.", &json!({})),
            says("Proposed the first draft."),
            email(
                "Actually the subject was wrong, here is the fix.",
                &corrected,
            ),
            says("Proposed the corrected draft."),
        ]),
    )
    .start();
    let id = common::opened(&live.base, "A morning");
    let first = common::said(&live.base, &id, "propose the harrow reply");
    assert_eq!(proposals(&first).len(), 1);

    let second = common::said(&live.base, &id, "fix the subject and resend");
    assert_eq!(proposals(&second).len(), 2, "{:?}", proposals(&second));
    check(
        "the revision",
        &second,
        &[
            // Never a dismissal in Ada's own words.
            ("/proposals/0/state", is("superseded")),
            ("/proposals/1/state", is("standing")),
        ],
    );
}

/// `withdraw_proposal` leaves none waiting and reads as withdrawn with the reason, never as the
/// owner's no.
#[test]
fn withdraw_leaves_none_waiting() {
    let why = "He called counsel directly; this draft is moot.";
    let withdraw = call(
        "He called and it is resolved, withdrawing this.",
        "withdraw_proposal",
        &json!({"index": 0, "why": why}),
    );
    let live = world(
        "secretary-decision-withdraw",
        model([
            email("Here is the draft.", &json!({})),
            says("Proposed."),
            withdraw,
            says("Withdrawn."),
        ]),
    )
    .start();
    let (id, _) = exchange(&live, "propose the harrow reply");
    let after = common::said(
        &live.base,
        &id,
        "he called counsel himself, withdraw the draft",
    );
    assert_eq!(
        proposals(&after).len(),
        1,
        "withdrawing appends no new proposal"
    );
    check(
        "the withdrawal",
        &after,
        &[
            ("/proposals/0/state", is("withdrawn")),
            ("/proposals/0/outcome", is(why)),
        ],
    );
    assert!(live.sent.sent().is_empty(), "withdrawing sends nothing");
}

fn inbox(base: &str) -> Vec<Value> {
    common::inbox_listing(base, "2026-10-03T12:00:00")
}

#[test]
fn the_inbox_lists_each_proposal_and_where_it_stands() {
    let to_mira = email("Here is the reply.", &json!({"to": "mira@example.test"}));
    let live = World::ada("secretary-inbox-route")
        .model(model([
            email("Here is the reply.", &json!({})),
            says("Proposed."),
            to_mira,
            says("Proposed."),
            says("Understood."),
        ]))
        .start();
    let (tapped, _) = exchange(&live, "propose the harrow reply");
    let (dismissed, _) = exchange(&live, "propose the harrow reply again");

    let before = inbox(&live.base);
    assert_eq!(before.len(), 2, "{before:?}");
    assert!(
        before
            .iter()
            .all(|row| row["state"]["kind"] == "open" && row["value"] == "absent")
    );
    assert_eq!(before[0]["asked"], json!(format!("proposal:{tapped}/0")));

    tap(&live, &tapped).expect(200, &[]);
    assert_eq!(live.sent.sent().len(), 1);
    dismiss(&live, &dismissed, "wrong person, this goes to Mira").expect(200, &[]);
    let after = inbox(&live.base);
    assert_eq!(after[0]["state"]["kind"], "completed", "{after:?}");
    assert_eq!(after[1]["state"]["kind"], "cancelled", "{after:?}");
    assert!(after[1]["state"]["at"].is_string(), "{after:?}");

    let fold = live.get("fold", "/api/fold").expect(200, &[]);
    assert!(
        fold.body["entries"]
            .as_array()
            .expect("entries")
            .iter()
            .all(|entry| entry["authored"]["block"]["kind"] != "decision"),
        "a proposal writes nothing on life: {:?}",
        fold.body
    );
}

/// A world whose first send fails with `failure`.
fn failing(tag: &str, failure: suzatary_inbox::secretary::responded::Performed) -> Live {
    World::ada(tag)
        .model(script())
        .served(move |server| server.failing([failure]))
        .start()
}

#[test]
fn a_send_that_sent_nothing_is_tried_again() {
    let reason = "auth: the tenant has SMTP AUTH off".to_owned();
    let live = failing(
        "secretary-decision-failed-send",
        suzatary_inbox::secretary::responded::Tried::NotSent { reason }.into(),
    );
    let (id, _) = exchange(&live, "propose the harrow reply");

    // A refused send is recorded, not a 500.
    tap(&live, &id).expect(
        200,
        &[
            ("/proposals/0/state", is("failed")),
            ("/proposals/0/tries", is(1)),
            ("/proposals/0/card/answers/0/label", is("Try again")),
        ],
    );
    assert!(live.sent.sent().is_empty());

    tap(&live, &id).expect(
        200,
        &[
            ("/proposals/0/state", is("sent")),
            ("/proposals/0/tries", is(2)),
        ],
    );
    assert_eq!(live.sent.sent().len(), 1, "sent once, by the second tap");
    // The send on record answers.
    tap(&live, &id).expect(200, &[("/proposals/0/state", is("sent"))]);
    assert_eq!(live.sent.sent().len(), 1, "a sent message is sent once");
}

#[test]
fn a_send_that_may_have_gone_is_never_sent_again() {
    let reason = "the message was handed over and no answer came: reset".to_owned();
    let live = failing(
        "secretary-decision-unknown-send",
        suzatary_inbox::secretary::responded::Done::MayHaveGone { reason }.into(),
    );
    let (id, _) = exchange(&live, "propose the harrow reply");
    tap(&live, &id).expect(
        200,
        &[
            ("/proposals/0/state", is("unknown")),
            ("/proposals/0/card/answers", is(json!([]))),
        ],
    );
    assert_eq!(
        inbox(&live.base)[0]["state"]["kind"],
        "open",
        "listed while it may have gone"
    );
    // The response on record answers.
    tap(&live, &id).expect(200, &[("/proposals/0/state", is("unknown"))]);
    // No answer settles a send that may have gone.
    dismiss(&live, &id, "it went, Sent has it")
        .expect(200, &[("/proposals/0/state", is("unknown"))]);
    assert!(live.sent.sent().is_empty(), "never sent at all");
}

#[test]
fn the_same_email_proposed_twice_is_one_object_and_sends_once() {
    let proposing = email("Here is the reply.", &json!({}));
    let live = World::ada("secretary-same-email-twice")
        .model(model([
            proposing.clone(),
            says("Proposed."),
            proposing,
            says("Proposed again."),
        ]))
        .start();
    let (one, _) = exchange(&live, "propose the harrow reply");
    let (two, _) = exchange(&live, "propose the harrow reply");
    assert_ne!(one, two, "two conversations");
    assert_eq!(inbox(&live.base).len(), 1, "one object");

    tap(&live, &one).expect(200, &[]);
    tap(&live, &two).expect(200, &[("/proposals/0/state", is("sent"))]);
    assert_eq!(live.sent.sent().len(), 1, "sent once");
}

#[test]
fn a_send_that_sent_nothing_may_be_dismissed() {
    let reason = "connect: refused".to_owned();
    let live = failing(
        "secretary-decision-failed-dismissed",
        suzatary_inbox::secretary::responded::Tried::NotSent { reason }.into(),
    );
    let (id, _) = exchange(&live, "propose the harrow reply");
    tap(&live, &id).expect(200, &[]);
    dismiss(&live, &id, "not now").expect(200, &[("/proposals/0/state", is("dismissed"))]);
}

#[test]
fn a_photo_is_kept_served_as_an_image_and_named_by_a_turn() {
    let live = world("photo", script()).start();
    let base = &live.base;
    // FF D8 FF E0 starts a JPEG, which is all the sniff reads. A photo has no name, and is kept
    // on the box.
    let kept = live.put("keep", &uploads_path(&JPEG, None), &JPEG).expect(
        200,
        &[
            ("/kind", is("kept")),
            ("/file/media_type", is("image/jpeg")),
            ("/file/name", is("")),
            ("/file/private", is("")),
        ],
    );
    let id = kept.body["file"]["id"].as_str().expect("an id").to_owned();
    // The same bytes put by a second request are the one file, answered as before.
    let again = live
        .put_drawing(
            "again",
            &uploads_path(&JPEG, None),
            &JPEG,
            "fedcba9876543210fedcba9876543210",
        )
        .expect(200, &[]);
    assert_eq!(again.body, kept.body);
    let mut served = common::get(&format!("{base}/api/secretary/attachments/{id}"));
    assert_eq!(common::status(&served), 200);
    assert_eq!(
        served.headers().get("content-type").expect("typed"),
        "image/jpeg"
    );
    assert_eq!(
        served
            .headers()
            .get("x-content-type-options")
            .expect("nosniff"),
        "nosniff"
    );
    assert_eq!(
        served.body_mut().read_to_vec().expect("a body"),
        [0xFF, 0xD8, 0xFF, 0xE0]
    );

    let conversation = common::opened(base, "A photo");
    let photo: suzatary_held::attachment::Attachment =
        serde_json::from_value(kept.body["attachment"].clone())
            .expect("the file as a turn holds it");
    let _ = common::say_with(base, &conversation, "", vec![], vec![photo]);
}

/// A PDF naming an SSN is held for the owner, then kept in the owner's Drive on the owner's say: the first
/// upload keeps nothing and says why; the second, marked private, goes to the vault and leaves
/// only a note on the box, which a turn names and the file route will not serve.
#[test]
fn a_pdf_naming_an_ssn_is_held_then_kept_privately_in_the_drive() {
    let live = World::ada("private").model(script()).start();
    let base = &live.base;
    let w2 = common::pdf_saying("SSN 123-45-6789 wages 70000");
    let upload = |step, private: Option<&str>| live.put(step, &uploads_path(&w2, private), &w2);

    upload("held", None).expect(
        200,
        &[
            ("/kind", is("sensitive")),
            ("/why", has("identity number")),
            ("/folder", is("/my-files/Suzatary/Private")),
        ],
    );
    assert!(
        live.vault.0.lock().expect("unpoisoned").is_empty(),
        "nothing kept yet"
    );

    let kept = upload("kept", Some("w2.pdf")).expect(200, &[("/kind", is("kept"))]);
    let id = kept.body["file"]["id"].as_str().expect("an id").to_owned();
    let drive_name = format!("{} w2.pdf", &id[..8]);
    let private = format!("/my-files/Suzatary/Private/{drive_name}");
    check(
        "kept",
        &kept.body,
        &[("/file/private", is(private.as_str()))],
    );
    assert_eq!(
        live.vault.0.lock().expect("unpoisoned").as_slice(),
        [(drive_name, w2)]
    );
    live.get("served", &format!("/api/secretary/attachments/{id}"))
        .expect(404, &[]);

    let conversation = common::opened(base, "Taxes");
    let held: suzatary_held::attachment::Attachment =
        serde_json::from_value(kept.body["attachment"].clone())
            .expect("the file as a turn holds it");
    let renamed = held.clone().named("renamed.pdf").expect("a name");
    let refused = common::sealed(
        base,
        &conversation,
        &common::question(base, "send this", vec![], vec![renamed]),
    );
    assert!(
        common::refused_line(base, &refused).contains("not as the box holds it"),
        "a private file is named when it was kept, never by the page"
    );
    let _ = common::say_with(
        base,
        &conversation,
        "send this to the accountant",
        vec![],
        vec![held],
    );
    let said = common::settled(base, &conversation);
    check(
        "the turn",
        &said,
        &[
            ("/turns/0/attachments/0/name", is("w2.pdf")),
            ("/turns/0/attachments/0/private", is(private.as_str())),
        ],
    );
}

thread_local! {
    static KEPT: std::cell::RefCell<std::collections::BTreeMap<String, Value>> =
        std::cell::RefCell::default();
}

fn uploaded(live: &Live, bytes: &[u8], name: &str, private: bool) -> Value {
    let answered = live
        .put(
            "upload",
            &uploads_path(bytes, private.then_some(name)),
            bytes,
        )
        .expect(200, &[])
        .body;
    if let Some(id) = answered["file"]["id"].as_str() {
        KEPT.with(|kept| {
            kept.borrow_mut()
                .insert(id.to_owned(), answered["attachment"].clone())
        });
    }
    answered
}

fn sending(base: &str, id: &str, say: &str, files: &[(&str, &str)]) -> Value {
    let attachments = files
        .iter()
        .map(|(file, name)| {
            let kept = KEPT.with(|kept| kept.borrow()[*file].clone());
            let attachment: suzatary_held::attachment::Attachment =
                serde_json::from_value(kept).expect("the file as a turn holds it");
            match attachment.private {
                Some(_) => attachment,
                None => attachment.named(name).expect("a name"),
            }
        })
        .collect();
    let _ = common::say_with(base, id, say, vec![], attachments);
    common::settled(base, id)
}

/// `pdf` uploaded and sent in a new conversation, "A lease": its file id and the conversation.
fn lease_sent(live: &Live, pdf: &[u8]) -> (String, String) {
    let lease = uploaded(live, pdf, "lease.pdf", false)["file"]["id"]
        .as_str()
        .expect("an id")
        .to_owned();
    let sent_in = common::opened(&live.base, "A lease");
    sending(
        &live.base,
        &sent_in,
        "here is the lease",
        &[(&lease, "lease.pdf")],
    );
    (lease, sent_in)
}

fn verb_answers(payload: &Value, verb: &str) -> Vec<Value> {
    turns(payload)
        .iter()
        .filter(|turn| turn["who"] == "verb" && turn["verb"] == verb)
        .map(|turn| {
            let text = turn["text"].as_str().expect("an answer");
            serde_json::from_str(text).unwrap_or_else(|_| Value::from(text))
        })
        .collect()
}

fn searches(queries: &[&str]) -> Value {
    json!(
        queries
            .iter()
            .map(|q| json!({"verb": "search", "args": {"query": q}}))
            .collect::<Vec<_>>()
    )
}

/// A PDF sent in one conversation is found from another by `search`, with its file id, its
/// conversation and its turn, beside the mail; `upload_read` hands it over as itself. A PDF
/// naming an SSN is found by nothing while the box holds it back, and by its redacted text once
/// the owner keeps it private and sends it; the number itself is never found.
#[test]
fn a_file_sent_in_a_chat_is_found_by_search_and_a_held_one_only_once_released() {
    let look =
        |text: &str, queries: &[&str]| json!({"say": text, "calls": searches(queries)}).to_string();
    let live = World::ada("upload-search")
        .model(model([
            says("Kept the lease."),
            look(
                "Looking.",
                &["SSN", "lease unit", "from:landlord@example.test lease"],
            ),
            says("The lease is in A lease."),
            says("Kept the form."),
            look("Looking again.", &["SSN", "123-45-6789"]),
            says("The form is in A lease."),
        ]))
        .start();
    let base = &live.base;
    let (lease, sent_in) = lease_sent(&live, &common::pdf_saying("Lease for unit 4"));
    let w2 = common::pdf_saying("SSN 123-45-6789");
    assert_eq!(uploaded(&live, &w2, "w2.pdf", false)["kind"], "sensitive");

    let asking = common::opened(base, "Where is it");
    let first = verb_answers(&sending(base, &asking, "find my papers", &[]), "search");
    assert_eq!(first.len(), 3, "{first:?}");
    assert_eq!(
        first[0]["files"]["found"],
        json!([]),
        "a held-back file is found by nothing"
    );
    let found = &first[1]["files"]["found"];
    assert_eq!(found.as_array().map(Vec::len), Some(1), "{found}");
    check(
        "the lease",
        &found[0],
        &[
            ("/file", is(lease.as_str())),
            ("/name", is("lease.pdf")),
            ("/conversation", is(sent_in.as_str())),
            ("/turn", is(0)),
            ("/said", is("here is the lease")),
            ("/excerpt", has("unit 4")),
        ],
    );
    assert!(
        first[1]["mail"].is_array(),
        "the mail is answered beside it"
    );
    // A mail field is not a question for a file.
    check(
        "the mail field",
        &first[2],
        &[("/files/not_searched", has("from:"))],
    );

    let w2 = uploaded(&live, &w2, "w2.pdf", true)["file"]["id"]
        .as_str()
        .expect("an id")
        .to_owned();
    sending(base, &sent_in, "and my tax form", &[(&w2, "w2.pdf")]);
    let again = verb_answers(&sending(base, &asking, "and now?", &[]), "search");
    assert_eq!(
        again.len(),
        5,
        "the first round's three, then this round's two"
    );
    let found = &again[3]["files"]["found"];
    assert_eq!(found.as_array().map(Vec::len), Some(1), "{found}");
    check(
        "the form",
        &found[0],
        &[
            ("/file", is(w2.as_str())),
            ("/conversation", is(sent_in.as_str())),
            ("/private", has("/my-files/Suzatary/Private/")),
        ],
    );
    assert_eq!(
        again[4]["files"]["found"],
        json!([]),
        "the number itself is never indexed"
    );
}

#[test]
fn erasing_the_turn_that_sent_a_file_takes_it_out_of_the_index() {
    let look = json!({"say": "Looking.", "calls": searches(&["lease unit"])}).to_string();
    let live = World::ada("upload-erase")
        .model(model([
            says("Kept the lease."),
            look.clone(),
            says("The lease is in A lease."),
            look,
            says("The lease is gone."),
        ]))
        .start();
    let base = &live.base;
    let (lease, sent_in) = lease_sent(&live, &common::pdf_saying("Lease for unit 4"));
    let asking = common::opened(base, "Where is it");
    let first = verb_answers(&sending(base, &asking, "the lease?", &[]), "search");
    assert_eq!(first[0]["files"]["found"][0]["file"], lease);
    let entry = live
        .fakes
        .root
        .join("secretary/upload-index")
        .join(format!("{lease}.json"));
    assert!(entry.exists(), "the lease's words are in the index");

    let _ = common::erased(base, &sent_in, &[0]);
    assert!(
        !entry.exists(),
        "erasing its turn takes its words out of the index"
    );
    let last = verb_answers(&sending(base, &asking, "and now?", &[]), "search");
    assert_eq!(
        last.last().expect("this round's search")["files"]["found"],
        json!([]),
        "an erased upload is found by nothing"
    );
}

/// A search answer is stored at most 64 KiB like every verb's answer, and the files lead it, so
/// an answer cut for a flood of mail rows still stores the file it found.
#[test]
fn a_search_answer_is_stored_within_the_cap_and_keeps_its_files() {
    let corpus = (0..2000).fold(common::FakeCorpus::new(), |corpus, n| {
        corpus.with(common::FakeMessage {
            hash: format!("{n:064x}"),
            thread: format!("thread-{n}"),
            sender: "clerk@example.test".to_owned(),
            subject: format!("Lease renewal notice {n}"),
            body: String::new(),
            timestamp: "2026-09-25 09:00".to_owned(),
        })
    });
    let look = json!({"say": "Looking.", "calls": searches(&["lease"])}).to_string();
    let live = World::ada("upload-search-cap")
        .faked(|fakes| fakes.corpus(corpus))
        .model(model([says("Kept."), look, says("Found it.")]))
        .start();
    let (lease, id) = lease_sent(&live, &common::pdf_saying("Lease for unit 4"));
    let payload = sending(&live.base, &id, "find the lease", &[]);
    let stored = turns(&payload)
        .iter()
        .find(|turn| turn["who"] == "verb" && turn["verb"] == "search")
        .and_then(|turn| turn["text"].as_str())
        .expect("the search's answer");
    assert!(
        stored.len() <= suzatary_memory::secretary::line_words::STORED_ANSWER_BYTES,
        "{} bytes stored",
        stored.len()
    );
    assert!(
        stored.ends_with("of this answer were not stored]"),
        "the cut is said"
    );
    assert!(
        stored.contains(&lease),
        "the file leads, so the cut keeps it"
    );
}

#[test]
fn upload_read_opens_a_file_a_turn_sent_and_no_other() {
    let lease_pdf = common::pdf_saying("Lease for unit 4");
    let never = suzatary_held::attachment::AttachmentId::of(b"never sent");
    let own = suzatary_held::attachment::AttachmentId::of(&lease_pdf);
    let reading = json!({"say": "Opening.", "calls": [
        {"verb": "upload_read", "args": {"file": own.to_string()}},
        {"verb": "upload_read", "args": {"file": never.to_string()}},
    ]});
    let live = World::ada("upload-read")
        .model(model([
            says("Kept."),
            reading.to_string(),
            says("Read it."),
        ]))
        .start();
    let (lease, id) = lease_sent(&live, &lease_pdf);
    let payload = sending(&live.base, &id, "read it back", &[]);
    let reads: Vec<&Value> = turns(&payload)
        .iter()
        .filter(|turn| turn["who"] == "verb" && turn["verb"] == "upload_read")
        .collect();
    assert_eq!(reads.len(), 2, "{payload}");
    check(
        "the sent file",
        reads[0],
        &[("/outcome/is", is("answered"))],
    );
    let read: Value =
        serde_json::from_str(reads[0]["text"].as_str().expect("an answer")).expect("JSON");
    check(
        "its answer",
        &read,
        &[
            ("/file", is(lease.as_str())),
            ("/media", is("application/pdf")),
        ],
    );
    check(
        "the other",
        reads[1],
        &[("/outcome/is", is("refused")), ("/text", has("never sent"))],
    );
}

/// Law: the erasure of the one message that holds a file takes both of the box's copies of it, and
/// the conversation answers again over the turn that had read it.
#[test]
fn an_erased_message_takes_its_file_and_the_conversation_goes_on() {
    let lease_pdf = common::pdf_saying("Lease for unit 4");
    let own = suzatary_held::attachment::AttachmentId::of(&lease_pdf);
    let live = World::ada("upload-erased")
        .model(model([
            says("Kept."),
            call("Opening.", "upload_read", &json!({"file": own.to_string()})),
            says("Read it."),
            says("Still here."),
        ]))
        .start();
    let (lease, id) = lease_sent(&live, &lease_pdf);
    sending(&live.base, &id, "read it back", &[]);
    let held = format!("/api/secretary/attachments/{lease}");
    live.get("before", &held).expect(200, &[]);

    let _ = common::erased(&live.base, &id, &[0]);

    live.get("after", &held).expect(404, &[]);
    assert_eq!(copies_of(&live.fakes.root, &lease_pdf), 0);
    let payload = sending(&live.base, &id, "are you there?", &[]);
    let last = turns(&payload).last().expect("a turn");
    check("the answer", last, &[("/text", is("Still here."))]);
}

fn copies_of(root: &std::path::Path, bytes: &[u8]) -> usize {
    std::fs::read_dir(root)
        .expect("a directory")
        .map(|entry| entry.expect("an entry").path())
        .map(|path| {
            if path.is_dir() {
                copies_of(&path, bytes)
            } else {
                usize::from(std::fs::read(&path).is_ok_and(|held| held == bytes))
            }
        })
        .sum()
}

/// Bytes that are not an image, an unstored photo, and a malformed id are refused by name.
#[test]
fn what_is_not_a_stored_photo_is_refused() {
    let live = world("notaphoto", script()).start();
    let base = &live.base;
    live.put("svg", &uploads_path(b"<svg/>", None), b"<svg/>")
        .expect(400, &[]);
    // Bytes under another's name are refused, and nothing is kept under either.
    let other = [0xFF, 0xD8, 0xFF, 0xE1];
    live.put("another name", &uploads_path(&JPEG, None), &other)
        .expect(400, &[("/error", has("these bytes are not"))]);
    live.get(
        "neither",
        &format!(
            "/api/secretary/attachments/{}",
            suzatary_held::attachment::AttachmentId::of(&other)
        ),
    )
    .expect(404, &[]);
    live.get(
        "nor",
        &format!(
            "/api/secretary/attachments/{}",
            suzatary_held::attachment::AttachmentId::of(&JPEG)
        ),
    )
    .expect(404, &[]);

    let conversation = common::opened(base, "No photo");
    let nobody_stored = suzatary_held::attachment::Attachment::accept(&[0xFF, 0xD8, 0xFF, 0xE0, 7])
        .expect("a photo");
    let unknown = common::sealed(
        base,
        &conversation,
        &common::question(base, "look", vec![], vec![nobody_stored]),
    );
    assert!(
        common::refused_line(base, &unknown).contains("no upload"),
        "a photo nobody stored"
    );
    // An id is 64 hex digits and nothing else.
    live.get("path", "/api/secretary/attachments/..%2F..%2Fetc")
        .expect(400, &[]);
}
