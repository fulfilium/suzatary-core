//! "Sign in with Google" through the real routes, against a fake Google
//! (`common::fake_google`).

use crate::common;
use common::fake_google::{self, FakeGoogle};
use common::scene::{Live, World, check, has, is, lacks};

use std::sync::Arc;

use common::{CheckRecorder, EditsRecorder, SecretRecorder, SettingsFixture};
use serde_json::{Value, json};
use suzatary_connect::settings::Configuration as _;
use suzatary_google::calendar::effect::Calendar as _;
use suzatary_grant::Client;
use suzatary_io_mail::google::{Google, Grant, Grants};
use suzatary_mail::mail::account::{MailAccount, Sync};
use suzatary_mail::mail::address::EmailAddress;

const ADA: &str = "ada@example.test";

/// Where a second writer's browser connects from: another loopback address, which the fake
/// daemon names as another login.
const SECOND: std::net::IpAddr = std::net::IpAddr::V4(std::net::Ipv4Addr::new(127, 0, 0, 2));

const GRANT: &str = "GOOGLE_GRANT_ADA_AT_EXAMPLE_TEST";

fn ada() -> EmailAddress {
    EmailAddress::new(ADA).expect("an address")
}

/// A plugin account, whose Google grant the calendars read.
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

struct Serving {
    live: Live,
    fake: FakeGoogle,
    secrets: Arc<SecretRecorder>,
    edits: Arc<EditsRecorder>,
}

impl std::ops::Deref for Serving {
    type Target = Live;
    fn deref(&self) -> &Live {
        &self.live
    }
}

fn serving(tag: &str) -> Serving {
    serving_as(tag, plugged(), |world| world)
}

fn scripted(tag: &str, sync: Sync, model: common::FakeModel) -> Serving {
    serving_as(tag, sync, |world| world.model(model))
}

fn serving_as(tag: &str, sync: Sync, vary: impl FnOnce(World) -> World) -> Serving {
    let fake = FakeGoogle::start(0, ADA);
    let secrets = Arc::new(SecretRecorder::new());
    let declared = suzatary_connect::connect::Declared {
        accounts: vec![account(sync)],
        ..suzatary_connect::connect::Declared::default()
    };
    let settables = suzatary_connect::settings::Settables::derive(
        suzatary_io_model::model::TOKEN,
        [],
        None,
        &[],
    )
    .join(suzatary_connect::settings::Settables::google(
        &declared.accounts,
    ));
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
    let (endpoints, kept, counted) = (
        suzatary_google::google::Endpoints::at(&fake.base),
        Arc::clone(&secrets),
        Arc::clone(&checks),
    );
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
                    .google(endpoints, kept as _)
                    .checks(counted)
                    .real_acts_over_instance(
                        common::again(&fakes.conversations),
                        common::ScriptedOauth::new(Vec::new()),
                    )
            }
        });
    Serving {
        live: vary(world).start(),
        fake,
        secrets,
        edits,
    }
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

impl Serving {
    fn declared(&self) -> Vec<MailAccount> {
        self.edits.declared().expect("the recorder reads").accounts
    }

    fn grants_over_the_fake(&self) -> Grants {
        grants_over(&self.fake, &self.secrets)
    }
}

fn grants_over(fake: &FakeGoogle, secrets: &Arc<SecretRecorder>) -> Grants {
    Grants::new(
        Google::new(suzatary_google::google::Endpoints::at(&fake.base)),
        Arc::clone(secrets) as _,
    )
}

/// The client kept, as a tapped client card keeps it.
fn keep_client(secrets: &SecretRecorder) {
    write(
        secrets,
        suzatary_google::google::CLIENT_ID,
        fake_google::CLIENT_ID,
    );
    write(
        secrets,
        suzatary_google::google::CLIENT_SECRET,
        fake_google::CLIENT_SECRET,
    );
}

fn write(secrets: &SecretRecorder, name: &str, value: &str) {
    use suzatary_connect::settings::Writes as _;
    let settables = suzatary_connect::settings::Settables::google(&[account(plugged())]);
    secrets
        .write_secret(
            &suzatary_connect::settings::Settable::mint(&settables, name).expect("declared"),
            &suzatary_base::capability::Secret::new(value),
        )
        .expect("written");
}

/// The client and Ada's grant kept, as the fake issued them.
fn keep_grant(s: &Serving) {
    let (_, grant) = granted(&s.fake);
    keep_client(&s.secrets);
    let kept = suzatary_google::google::KeptGrant {
        parts: grant.parts,
        refresh: grant.refresh,
    };
    write(&s.secrets, GRANT, kept.print().expose());
}

/// The fake told of a refresh token, and the grant for Ada that holds it, under the fake's client.
fn granted(fake: &FakeGoogle) -> (Google, Grant) {
    const REFRESH: &str = "1//fake-refresh-1";
    fake.issuing(REFRESH);
    let grant = Grant {
        account: ada(),
        client: Client {
            id: suzatary_grant::ClientId::parse(fake_google::CLIENT_ID).expect("an id"),
            secret: suzatary_grant::ClientSecret::parse(fake_google::CLIENT_SECRET)
                .expect("a secret"),
        },
        refresh: suzatary_grant::RefreshToken::parse(REFRESH).expect("a token"),
        parts: suzatary_google::google::Scopes::all(),
    };
    let google = Google::new(suzatary_google::google::Endpoints::at(&fake.base));
    (google, grant)
}

/// A revoked grant, or one a client in Testing ended after 7 days, reads as the sign-in its fix
/// card asks for; a missing client as the client's.
#[test]
fn a_revoked_grant_needs_the_sign_in_and_a_missing_client_the_client() {
    let fake = FakeGoogle::start(0, ADA);
    let secrets = Arc::new(SecretRecorder::new());
    let grants = grants_over(&fake, &secrets);
    let refused = grants.live(&ada()).expect_err("no client is kept");
    assert_eq!(
        refused.class(),
        suzatary_mail::mail::fault::Fault::Unresolved
    );

    keep_client(&secrets);
    let unsigned = grants.live(&ada()).expect_err("never signed in");
    assert_eq!(
        unsigned.class(),
        suzatary_mail::mail::fault::Fault::NeedsLogin
    );

    write(&secrets, GRANT, "mail,calendar 1//not-one-google-issued");
    let lapsed = grants.live(&ada()).expect_err("Google refuses it");
    assert_eq!(
        lapsed.class(),
        suzatary_mail::mail::fault::Fault::NeedsLogin
    );
    assert!(lapsed.to_string().contains("7 days"), "{lapsed}");
}

#[test]
fn the_calendars_are_read_bounded_and_learned_once() {
    let fake = FakeGoogle::start(0, ADA);
    fake.answering_events(400);
    let (google, grant) = granted(&fake);

    let now = chrono::NaiveDate::from_ymd_opt(2026, 10, 17)
        .and_then(|day| day.and_hms_opt(9, 0, 0))
        .expect("an instant");
    let read = google.occurrences(&grant, now).expect("occurrences");
    assert_eq!(
        read.len(),
        2 * suzatary_google::calendar::EVENTS,
        "two calendars, each read to its bound"
    );
    let root = common::scratch("google-calendar");
    let at = prodrome_data::literal::Datetime::new(2026, 10, 17, 9, 0, 0, 0).expect("an instant");
    let learn = || {
        suzatary_io_mail::calendar::learn(
            &root,
            suzatary_google::calendar::Provider::Google,
            &read,
            at,
        )
        .expect("learned")
    };
    assert_eq!(learn().written, read.len());
    let again = learn();
    assert_eq!(
        (again.written, again.known),
        (0, read.len()),
        "learned once"
    );
    let days = suzatary_io_chains::calendar::Clocked::new([root], suzatary_base::zone::Zone::UTC)
        .days(
            chrono::NaiveDate::from_ymd_opt(2026, 10, 19).expect("a day"),
            1,
        )
        .expect("the calendar reads");
    assert_eq!(days[0].entries.len(), read.len());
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

#[test]
fn an_event_is_written_only_by_its_tapped_card() {
    let model = event_model(
        &json!({ "place": "Main St 4" }),
        &["Proposed. Tap it to add it.", "Understood."],
    );
    let s = scripted("google-event", plugged(), model);
    keep_grant(&s);
    let id = event_proposed(&s.base);
    assert!(s.fake.inserted().is_empty(), "proposing writes nothing");

    let after = s.tapped(&id, 0, &json!({}), "acted");
    let inserted = s.fake.inserted();
    let named = inserted[0]["id"].as_str().unwrap_or_default().to_owned();
    assert_eq!(
        inserted,
        vec![json!({
            "id": named,
            "summary": "Dentist",
            "location": "Main St 4",
            "start": {"dateTime": "2026-10-20T14:00:00Z"},
            "end": {"dateTime": "2026-10-20T14:45:00Z"},
        })]
    );
    check(
        "the outcome names the event the insert carried",
        &after,
        &[("/proposals/0/outcome", has(&format!("as event {named}")))],
    );
}

/// An event with attendees shows them on its card, and only the tap writes it: with a Meet link
/// requested, the invitations sent, and each attendee once.
#[test]
fn an_event_with_attendees_is_tapped_into_an_invitation_with_a_meet_link() {
    let model = event_model(
        &json!({
            "attendees": ["bea@example.test", "cy@example.test", "bea@example.test"],
            "why": "the owner asked to invite Bea and Cy",
        }),
        &["Proposed. Tap it to send the invitations."],
    );
    let s = scripted("google-invite", plugged(), model);
    keep_grant(&s);
    let id = event_proposed(&s.base);
    s.read(
        "the card names each attendee once",
        &id,
        &[(
            "",
            has("inviting bea@example.test, cy@example.test with a Google Meet link"),
        )],
    );
    assert!(s.fake.inserted().is_empty(), "nothing before the tap");
    s.tapped(&id, 0, &json!({}), "acted");
    let inserted = s.fake.inserted();
    let meet = &inserted[0]["conferenceData"]["createRequest"];
    assert_eq!(
        (
            inserted[0]["attendees"].clone(),
            &meet["conferenceSolutionKey"]["type"]
        ),
        (
            json!([{"email": "bea@example.test"}, {"email": "cy@example.test"}]),
            &json!("hangoutsMeet")
        ),
    );
    assert_eq!(meet["requestId"], inserted[0]["id"]);
    let query = &s.fake.insert_queries()[0];
    assert_eq!(query["conferenceDataVersion"], "1");
    assert_eq!(query["sendUpdates"], "all");
}

/// The fix is performed by the same tap, and the account's mail stays where it was read, the
/// grant holding the calendars alone. A forged callback writes nothing.
/// The event's id is the box's, from its proposal: an insert of an id the calendar holds writes
/// nothing and answers that the event is there.
#[test]
fn an_insert_of_an_id_the_calendar_holds_answers_that_it_is_there() {
    let fake = FakeGoogle::start(0, ADA);
    let (google, grant) = granted(&fake);
    let start = chrono::NaiveDate::from_ymd_opt(2026, 10, 20)
        .and_then(|day| day.and_hms_opt(14, 0, 0))
        .expect("an instant");
    let event = suzatary_google::calendar::NewEvent::new(
        "Dentist",
        suzatary_google::calendar::When::timed(start, start + chrono::Duration::minutes(45))
            .expect("a span"),
        "",
    )
    .expect("an event");
    let effect_of = |id: &str| {
        suzatary_inbox::secretary::inbox::ProposalId::new(id)
            .expect("an id")
            .effect()
    };
    let effect = effect_of("p0123456789abcdef0123456789abcdef");
    let inserted = |effect| google.insert(&grant, &event, effect);
    assert_eq!(
        inserted(&effect),
        suzatary_io_mail::calendar::Inserted::Done
    );
    assert_eq!(
        inserted(&effect),
        suzatary_io_mail::calendar::Inserted::Held
    );
    let written = fake.inserted();
    assert_eq!(written.len(), 1, "the event, once");
    assert_eq!(
        written[0]["id"],
        effect.as_str(),
        "under the proposal's name"
    );
    let other = effect_of("p1123456789abcdef0123456789abcdef");
    assert_eq!(inserted(&other), suzatary_io_mail::calendar::Inserted::Done);
    assert_eq!(fake.inserted().len(), 2, "another proposal, another event");
}

#[test]
fn an_account_holding_a_calendar_grant_has_its_calendars_read() {
    let s = serving("google-calendars-held");
    keep_grant(&s);
    calendars_are_read(&s, &plugged());
}

/// An account of `sync` holding a calendar grant has its calendars read through it, its store
/// written and its health recorded, while its mail stays where it was read; an account holding
/// no grant is not read at all.
fn calendars_are_read(s: &Serving, sync: &Sync) {
    let grants = s.grants_over_the_fake();
    let unsigned = MailAccount {
        email: suzatary_mail::mail::account_email::AccountEmail::new("bo@example.test")
            .expect("a lower-case address"),
        subdir: "bo-at-example-test".to_owned(),
        sync: plugged(),
    };
    let scratch = suzatary_testkit::scratch("google");
    let root = scratch.path();
    let at = prodrome_data::literal::Datetime::new(2026, 10, 17, 9, 0, 0, 0).expect("an instant");
    // The unsigned account's store, written at an older schema, holds an address; it is not
    // fetched, and is emptied all the same.
    let address = format!("{}@{}", "mira", "example.invalid");
    let older = root.join(&unsigned.subdir);
    std::fs::create_dir_all(older.join("objects")).expect("a store");
    std::fs::write(older.join("schema"), "an older schema").expect("writes");
    std::fs::write(older.join("objects/kept.py"), &address).expect("writes");
    let (lines, healths, stored) = suzatary_cli::commands::calendars::read_calendars(
        &[account(sync.clone()), unsigned],
        &[],
        &grants,
        |account| root.join(&account.subdir),
        at,
    );
    assert!(stored, "{lines:?}");
    assert_eq!(
        lines.len(),
        1,
        "only the account holding a calendar grant: {lines:?}"
    );
    assert!(
        lines[0].starts_with(&format!("google {ADA}: ")),
        "{lines:?}"
    );
    assert!(lines[0].contains("occurrences read"), "{lines:?}");
    let key = suzatary_health::health::SourceKey::GoogleCalendar(
        suzatary_mail::mail::account_email::AccountEmail::folded(&ada()),
    );
    assert!(healths.health(&key).is_some(), "its calendars' health");
    assert!(
        root.join("ada-at-example-test").exists(),
        "its store is written"
    );
    assert_eq!(
        suzatary_testkit::files_holding(root, &address),
        Vec::<std::path::PathBuf>::new(),
        "a store at another schema is emptied though its account is not fetched"
    );
    assert_eq!(
        s.declared(),
        vec![account(sync.clone())],
        "its mail stays where it was read"
    );
}

/// Ada's Gmail table and the `googlecalendar` table that names its grant, as the plugins'
/// README spells the second.
const TABLES: &str = r#"
    [[plugins]]
    name = "gmail"
    from = "data:plugins/gmail"
    component = "sha256:0000000000000000000000000000000000000000000000000000000000000000"
    schema = "sha256:1111111111111111111111111111111111111111111111111111111111111111"
    origins = ["https://api.example.test"]
    [[plugins.grants]]
    name = "PLUGIN_GMAIL_ACCOUNT"
    purpose = ["read"]
    parts = ["calendar"]
    origin = "https://api.example.test"
    paths = ["/calendar/v3/"]
    [plugins.grants.flow]
    kind = "auth-code"
    authorize = "https://auth.example.test/authorize"
    token = "https://auth.example.test/token"
    client-id = "PLUGIN_GMAIL_CLIENT_ID"
    client-secret = "PLUGIN_GMAIL_CLIENT_SECRET"
    [[plugins.grants.flow.parts]]
    name = "calendar"
    sentence = "its calendars"
    scopes = ["https://api.example.test/calendar"]

    [[plugins]]
    name = "googlecalendar"
    from = "data:plugins/googlecalendar"
    component = "sha256:0000000000000000000000000000000000000000000000000000000000000000"
    schema = "sha256:1111111111111111111111111111111111111111111111111111111111111111"
    origins = ["https://api.example.test"]
    [[plugins.grants]]
    name = "PLUGIN_GMAIL_ACCOUNT"
    purpose = ["read"]
    parts = ["calendar"]
    origin = "https://api.example.test"
    paths = ["/calendar/v3/"]
"#;

/// An account whose calendars a `googlecalendar` table reads is left to that table, though its
/// Google grant holds the calendars: nothing is fetched, no store is written, and the line names
/// the table.
#[test]
fn an_account_a_googlecalendar_table_reads_is_skipped_by_the_old_reader() {
    #[derive(serde::Deserialize)]
    struct Instance {
        #[serde(deserialize_with = "suzatary_services::plugin::manifests")]
        plugins: Vec<suzatary_services::plugin::Manifest>,
    }
    let tables = toml::from_str::<Instance>(TABLES)
        .expect("two tables")
        .plugins;
    let s = serving("google-calendars-by-table");
    keep_grant(&s);
    let scratch = suzatary_testkit::scratch("google-by-table");
    let root = scratch.path();
    let at = prodrome_data::literal::Datetime::new(2026, 10, 17, 9, 0, 0, 0).expect("an instant");
    let (lines, healths, stored) = suzatary_cli::commands::calendars::read_calendars(
        &[account(plugged())],
        &tables,
        &s.grants_over_the_fake(),
        |account| root.join(&account.subdir),
        at,
    );
    assert!(stored, "{lines:?}");
    assert_eq!(
        lines,
        [format!("calendars {ADA}: read by its table googlecalendar")]
    );
    let key = suzatary_health::health::SourceKey::GoogleCalendar(
        suzatary_mail::mail::account_email::AccountEmail::folded(&ada()),
    );
    assert!(
        healths.health(&key).is_none(),
        "the table keeps its own health"
    );
    assert!(
        !root.join("ada-at-example-test").exists(),
        "its store is not written"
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
