//! A Google account's calendar events and table sign-in, through the real routes.

use crate::common;
use common::scene::{Live, World, check, has, is, lacks};

use std::sync::Arc;

use common::{CheckRecorder, EditsRecorder, SecretRecorder, SettingsFixture};
use serde_json::{Value, json};
use suzatary_mail::mail::account::{MailAccount, Sync};

const ADA: &str = "ada@example.test";

/// Where a second writer's browser connects from: another loopback address, which the fake
/// daemon names as another login.
const SECOND: std::net::IpAddr = std::net::IpAddr::V4(std::net::Ipv4Addr::new(127, 0, 0, 2));

/// A plugin account.
fn plugged() -> Sync {
    Sync::Plugin(suzatary_mail::mail::account::ByPlugin {
        plugin: "gmail".to_owned(),
        inbox_folders: suzatary_mail::mail::folders::Folders::inbox(),
        kept_folders: Vec::new(),
    })
}

fn account(sync: Sync) -> MailAccount {
    MailAccount {
        email: suzatary_mail::mail::account_email::AccountEmail::new(ADA)
            .expect("a lower-case address"),
        subdir: "ada-at-example-test".to_owned(),
        sync,
    }
}

fn serving(tag: &str) -> Live {
    serving_as(tag, plugged(), |world| world)
}

fn scripted(tag: &str, sync: Sync, model: common::FakeModel) -> Live {
    serving_as(tag, sync, |world| world.model(model))
}

fn serving_as(tag: &str, sync: Sync, vary: impl FnOnce(World) -> World) -> Live {
    let secrets = Arc::new(SecretRecorder::new());
    let declared = suzatary_connect::connect::Declared {
        accounts: vec![account(sync)],
        ..suzatary_connect::connect::Declared::default()
    };
    let settables =
        suzatary_connect::settings::Settables::derive(suzatary_io_model::model::TOKEN, None, &[]);
    let empty = SettingsFixture::empty();
    let accounts = suzatary_mail::mail::account::Roster::new(declared.accounts.clone())
        .expect("one account is a roster");
    let edits = Arc::new(EditsRecorder::declaring(declared));
    let checks = Arc::new(CheckRecorder::default());
    let settings = SettingsFixture {
        live: suzatary_server::serve::Live {
            settables,
            accounts,
            ..empty.live.clone()
        },
        secrets: Arc::clone(&secrets) as _,
        edits: Arc::clone(&edits) as _,
        ..empty
    };
    let counted = Arc::clone(&checks);
    let world = World::ada(tag)
        .writer("bea", SECOND)
        .faked(|fakes| {
            fakes.secrets(Arc::clone(&secrets) as _).mailbox(
                common::FakeMailbox::new()
                    .with_accounts(vec![ADA.to_owned()])
                    .with_message(MARKED_MAIL, marked_mail()),
            )
        })
        .served_over({
            move |fakes, server| {
                server
                    .settings(settings)
                    .checks(counted)
                    .real_acts_over_instance(
                        common::again(&fakes.conversations),
                        common::ScriptedOauth::new(Vec::new()),
                    )
            }
        });
    vary(world).start()
}

/// Words that stand only in the store's mail and in a card's recorded response, so an answer
/// that holds them read outside the round.
const MARKER: &str = "zebra-quartz-marker";

const MARKED_MAIL: &str = "a1b2c3d4e5f6a1b2";

fn marked_mail() -> suzatary_mail::mail::MailMessage {
    suzatary_mail::mail::MailMessage {
        row: suzatary_mail::mail::MailRow {
            hash: MARKED_MAIL.to_owned(),
            id: "marked@example.test".to_owned(),
            sender: "someone@example.test".to_owned(),
            subject: format!("About {MARKER}"),
            date: None,
            container: "inbox".to_owned(),
            account: ADA.to_owned(),
            disposition: suzatary_mail::mail::Disposed::Undecided,
            held: suzatary_held::held_value::Kinds::empty(),
        },
        thread: "000000000000c3fb".to_owned(),
        headers: Vec::new(),
        body: format!("Connect {MARKER}@example.test, please."),
        truncated: false,
        links: Vec::new(),
    }
}

fn unfollowing() -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .max_idle_connections(0)
        .build()
        .new_agent()
}

fn redirected(url: &str) -> (u16, String) {
    redirected_as(url, "a browser")
}

fn redirected_as(url: &str, agent: &str) -> (u16, String) {
    let answered = unfollowing()
        .get(url)
        .header("user-agent", agent)
        .call()
        .expect("the request completes");
    let location = answered
        .headers()
        .get("location")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    (answered.status().as_u16(), location)
}

fn event_args(over: &Value) -> Value {
    let mut args = json!({
        "act": "calendar_event", "account": ADA, "provider": "google", "title": "Dentist",
        "start": "2026-10-20T14:00:00Z", "end": "2026-10-20T14:45:00Z",
        "why": "the owner asked for the appointment in his calendar",
        "sources": "briefing:2026-10-17",
    });
    args.as_object_mut()
        .expect("an object")
        .extend(over.as_object().expect("an object").clone());
    args
}

fn propose_act(args: &Value) -> Value {
    json!({ "verb": "propose_act", "args": args })
}

/// A model that proposes the dentist's event, with `over` replacing any field, and then says
/// each of `then`.
fn event_model(over: &Value, then: &[&str]) -> common::FakeModel {
    let proposing =
        json!({ "say": "Here is the event.", "calls": [propose_act(&event_args(over))] });
    common::FakeModel::saying_owned(
        std::iter::once(proposing.to_string())
            .chain(then.iter().map(|say| json!({ "say": say }).to_string())),
    )
}

/// A line said before the round's closing reply joins that round (`Round::run` joins before every
/// ask), so the wait is for `idle`, not for the card.
pub(crate) fn event_proposed(base: &str) -> String {
    let id = common::opened(base, "The dentist");
    let proposed = common::said(base, &id, "put the dentist in my calendar");
    check(
        "the event is proposed",
        &proposed,
        &[("/proposals/0/act/kind", is("calendar_event"))],
    );
    id
}

/// A tap on an event of an account with no insert table sends nothing and says which table to
/// declare, so the owner can mend it and tap again.
#[test]
fn an_event_without_an_insert_table_is_not_sent_and_names_the_bundle() {
    let model = event_model(
        &json!({ "place": "Main St 4" }),
        &["Proposed. Tap it to add it.", "Understood."],
    );
    let s = scripted("google-event", plugged(), model);
    let id = event_proposed(&s.base);
    let after = s.tapped(&id, 0, &json!({}), "failed");
    check(
        "the outcome names the bundle that inserts",
        &after,
        &[("/proposals/0/outcome", has("googlecalendarinsert"))],
    );
}

/// An event with attendees shows them on its card, each once.
#[test]
fn an_event_with_attendees_shows_each_attendee_once() {
    let model = event_model(
        &json!({
            "attendees": ["bea@example.test", "cy@example.test", "bea@example.test"],
            "why": "the owner asked to invite Bea and Cy",
        }),
        &["Proposed. Tap it to send the invitations."],
    );
    let s = scripted("google-invite", plugged(), model);
    let id = event_proposed(&s.base);
    s.read(
        "the card names each attendee once",
        &id,
        &[(
            "",
            has("inviting bea@example.test, cy@example.test with a Google Meet link"),
        )],
    );
}

/// `propose_act` is clean (`taint`): no answer it gives, filed or refused, holds words from
/// outside the round.
#[test]
fn no_answer_of_propose_act_holds_words_from_outside_the_round() {
    let event = |over: Value| propose_act(&event_args(&over));
    let refusals = [
        event(json!({ "revises": 0 })),
        event(json!({ "serves": "todo:life/nosuchtodo" })),
        event(json!({})),
        propose_act(&json!({"act": "connect", "template": "no-such-template",
          "params": [], "why": "a mistake", "sources": ""})),
        propose_act(&json!({"act": "retract", "handle": "9+9",
          "why": "a mistake", "sources": "briefing:2026-10-17"})),
    ];
    let said = |say: &str, calls: &[Value]| json!({ "say": say, "calls": calls }).to_string();
    let model = common::FakeModel::saying_owned([
        said("Here is the event.", &[event(json!({}))]),
        r#"{"say": "Proposed."}"#.to_owned(),
        said("Trying.", &refusals),
        r#"{"say": "Done."}"#.to_owned(),
    ]);
    let s = scripted("google-clean-answers", plugged(), model);
    let id = event_proposed(&s.base);
    s.dismiss(&id, 0, &format!("not {MARKER}"))
        .expect(200, &[("/proposals/0/state", is("dismissed"))]);

    // A reading whose last line is an act says `idle` before the second round begins, so the wait
    // is for a reply after the act.
    let read = common::poll_conversation(&s.base, &id, |read| {
        let turns = read["turns"].as_array().map_or(&[][..], Vec::as_slice);
        let act = turns.iter().rposition(|turn| turn["who"] == "act");
        read["state"] == "idle"
            && act.is_some_and(|act| act + 1 < turns.len())
            && turns.last().is_some_and(|turn| turn["who"] == "model")
    });
    let answers: Vec<&Value> = (read["turns"].as_array().expect("turns").iter())
        .filter(|turn| turn["verb"] == "propose_act")
        .collect();
    assert_eq!(
        answers.len(),
        1 + refusals.len(),
        "one propose_act answer of the first round and one per refusal of the dismissal's:\n{}",
        common::told(&read)
    );
    for answer in &answers {
        check("an answer", answer, &[("/text", lacks(MARKER))]);
    }
    check(
        "the revision",
        answers[1],
        &[("/outcome/is", is("refused"))],
    );
}

/// The callback and consent routes of a table's grant open nothing for a state
/// the box never drew or a card that holds no consent.
#[test]
fn a_table_grants_callback_with_a_state_never_drawn_exchanges_nothing() {
    let s = serving("oauth-wrong-state");
    let forged = format!(
        "{}/api/oauth/callback?state=dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk&code=4%2Ffake-code-1",
        s.base
    );
    assert_eq!(redirected(&forged).0, 400);
    let stateless = format!("{}/api/oauth/callback?code=4%2Ffake-code-1", s.base);
    assert_eq!(redirected(&stateless).0, 400, "no state, no callback");
    let unopened = format!("{}/api/oauth/consent/p{}", s.base, "0".repeat(32));
    assert_eq!(
        redirected(&unopened).0,
        404,
        "a card holding no consent opens none"
    );
}
