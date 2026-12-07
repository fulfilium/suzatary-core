//! A connection's cards over a real server and a scratch instance file.

use crate::common;
use common::scene::{Live, Want, World, check, has, is, lacks, text};

use std::sync::Arc;

use common::{DeclaredStore, SecretRecorder, SettingsFixture};
use serde_json::{Value, json};
use suzatary_base::conversation_id::SETUP;
use suzatary_connect::connect::Connection;
use suzatary_inbox::secretary::acts::Act;

const INSTANCE: &str = r#"# Ada's box, a scratch copy.
repo = "/tmp/suzatary-connections-tap"
data = "/tmp/suzatary-connections-tap"

[signatures]
root = "836884e1723c7b17f8b87e76a0272f012de6cff08f134eb9dcdb2670695b1818"

[[chains]]
name = "life"
events = "events"
untrusted = []
actors = ["ada", "triage"]
owner = "ada"

[web]
viewers = ["ada@example.com"]
app_url = "https://example.test"

[web.act_as]
"ada@example.com" = "ada"

[web.serving]
host = "127.0.0.1"
port = 8787
tls_dir = "/var/lib/suzatary/tls"
dist = "web/dist"
briefings = "briefings"

[categories]
work = 0

[mail]
root = "Mail"
state = "state.json"
notmuch = "notmuch"
mbsyncrc = "mbsyncrc"
last_sync = "/tmp/suzatary-connections-tap-last-sync.json"
heartbeat = ".local/state/triage-heartbeat"

[[mail.accounts]]
email = "ada@example.test"
subdir = "ada-at-example-test"
sync = "gmail"
"#;

const LINK: &str = "https://cal.example.test/private-7f3a9c/basic.ics";

const CONNECT: &str = "connect";

/// A started server over a scratch instance file, and what it recorded of the secrets written.
struct Scene {
    live: Live,
    path: std::path::PathBuf,
    secrets: Arc<SecretRecorder>,
}

impl std::ops::Deref for Scene {
    type Target = Live;
    fn deref(&self) -> &Live {
        &self.live
    }
}

fn scratch(tag: &str) -> std::path::PathBuf {
    suzatary_testkit::this_test().join(format!("connections-{tag}.toml"))
}

fn edits(path: &std::path::Path) -> Arc<suzatary_cli::instance::InstanceEdits> {
    Arc::new(suzatary_cli::instance::InstanceEdits::new(
        path.to_owned(),
        common::release(),
    ))
}

fn plain(tag: &str) -> Scene {
    scene(tag, |world| world)
}

/// The GitHub tokens, which every deployment declares, are held, so each scene's cards are its own
/// connection's; a scene about them swaps this back with `effects`.
fn scene(tag: &str, vary: impl FnOnce(World) -> World) -> Scene {
    let path = scratch(tag);
    std::fs::write(&path, INSTANCE).expect("a scratch instance");
    let secrets = Arc::new(SecretRecorder::new());
    let (held, settings) = (Arc::clone(&secrets), path.clone());
    let world = World::ada(tag)
        .faked(|fakes| fakes.configuration(edits(&path)))
        .served(move |server| {
            server
                .effects(|effects| suzatary_server::server::Server {
                    secretary: suzatary_secretary::secretary::Secretary {
                        secrets: &GitHubHeld,
                        ..effects.secretary
                    },
                    ..effects
                })
                .settings(SettingsFixture {
                    edits: edits(&settings) as _,
                    secrets: held as _,
                    ..SettingsFixture::empty()
                })
        });
    Scene {
        live: vary(world).start(),
        path,
        secrets,
    }
}

struct GitHubHeld;

impl suzatary_connect::secrets::Secrets for GitHubHeld {
    fn secret_state(
        &self,
        settable: &suzatary_connect::settings::Settable,
    ) -> suzatary_connect::secrets::SecretState {
        if [
            suzatary_connect::settings::DATA_PUSH_TOKEN,
            suzatary_services::repos::TOKEN,
        ]
        .contains(&settable.name())
        {
            suzatary_connect::secrets::SecretState::Set
        } else {
            suzatary_connect::secrets::SecretState::Missing
        }
    }

    fn mail_grants(
        &self,
        _: &suzatary_mail::mail::account::MailAccount,
    ) -> suzatary_connect::secrets::MailGrants {
        suzatary_connect::secrets::MailGrants::default()
    }

    fn google_grant(
        &self,
        _: &suzatary_mail::mail::address::EmailAddress,
    ) -> suzatary_google::google::Held {
        suzatary_google::google::Held::NotSignedIn
    }
}

impl Scene {
    fn file(&self) -> String {
        std::fs::read_to_string(&self.path).expect("the file")
    }

    /// The instance file against one [`Want`] per row.
    fn file_is<const N: usize>(&self, wants: [Want; N]) {
        text("the instance file", &self.file(), wants);
    }

    /// `act` filed in the connect conversation as the setup agent files it.
    fn asking(self, act: Act) -> Self {
        self.ask(act);
        self
    }

    fn ask(&self, act: Act) {
        common::asked(&self.fakes, CONNECT, act);
    }

    /// The setup conversation's standing cards that `wanted` takes.
    fn standing(&self, wanted: impl Fn(&Value) -> bool) -> usize {
        let (_, conversations) = common::replicas(&self.base);
        if !conversations
            .iter()
            .any(|stored| stored.id.as_str() == SETUP.as_str())
        {
            return 0;
        }
        common::reading(&self.base, SETUP.as_str(), &[])["proposals"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|card| card["state"] == "standing" && wanted(card))
            .count()
    }
}

/// Waits for `done`, polled, for as long as a watcher may take.
fn until(done: impl Fn() -> bool) {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while !done() && std::time::Instant::now() < deadline {
        std::thread::park_timeout(std::time::Duration::from_millis(100));
    }
}

fn calendar_named(label: &str) -> Connection {
    Connection::parse("ics", &[label.to_owned()]).expect("a calendar")
}

fn calendar() -> Connection {
    calendar_named("Work")
}

fn lieer() -> Connection {
    Connection::parse("lieer", &["ada@example.test".to_owned()]).expect("an account")
}

fn microsoft() -> Connection {
    Connection::parse(
        "imap-device-code",
        &["bo@example.test".to_owned(), "consumers".to_owned()],
    )
    .expect("an account")
}

fn connect() -> Act {
    Act::Connect {
        connection: calendar(),
    }
}

fn disconnect(connection: Connection) -> Act {
    Act::Disconnect { connection }
}

fn plugin_by_hand(from: &str, extra: &str) -> String {
    format!(
        "\n[[plugins]]\nname = \"ics\"\nfrom = \"{from}\"\ncomponent = \"{nothing}\"\nschema = \"{nothing}\"\n\
         origins = [\"https://calendar.example.test\"]\n{extra}",
        nothing = suzatary_services::plugin::Digest::of(b""),
    )
}

/// A link from an origin the plugin may not reach is stored nowhere and its card says only the
/// origin, and Disconnect leaves the plugin, granted an origin its template does not name.
#[test]
fn a_calendar_is_connected_granted_and_removed_by_its_cards() {
    let s = plain("calendar").asking(connect());
    let setup = SETUP.as_str();
    let work = &json!({ "value": LINK });

    s.tapped(CONNECT, 0, &json!({}), "acted");
    assert!(s.file().starts_with(INSTANCE), "{}", s.file());
    s.file_is([has("credentials = [\"PLUGIN_ICS_WORK\"]")]);
    s.read(
        "the box asks for the link",
        setup,
        &[
            ("/proposals/0/act/kind", is("secret")),
            (
                "/proposals/0/act/label",
                is("your Work calendar's secret link"),
            ),
        ],
    );

    s.tap(setup, 0, work).expect(
        200,
        &[
            ("/proposals/0/state", is("failed")),
            ("/proposals/1/act/kind", is("grant")),
            ("/proposals/1/act/origin", is("https://cal.example.test")),
            ("", lacks("private-7f3a9c")),
        ],
    );
    assert!(s.secrets.calls().is_empty(), "nothing was stored");

    s.tapped(setup, 1, &json!({}), "acted");
    s.file_is([has("\"https://cal.example.test\"")]);
    s.tapped(setup, 0, work, "acted");
    assert_eq!(
        s.secrets.calls(),
        vec![("PLUGIN_ICS_WORK".to_owned(), LINK.to_owned())]
    );

    s.ask(disconnect(calendar()));
    s.tapped(CONNECT, 1, &json!({}), "acted");
    s.file_is([
        lacks("PLUGIN_ICS_WORK"),
        has("\"https://cal.example.test\""),
    ]);
    assert_eq!(
        s.secrets.cleared(),
        ["PLUGIN_ICS_WORK"],
        "its link goes too"
    );

    s.ask(connect());
    s.tap(CONNECT, 2, &json!({})).expect(200, &[]);
    let asked = common::reading(&s.base, setup, &[]);
    let last = asked["proposals"]
        .as_array()
        .and_then(|cards| cards.len().checked_sub(1));
    let again = format!("/proposals/{}", last.expect("a card"));
    check(
        "the link is asked for again",
        &asked,
        &[
            (&format!("{again}/act/kind"), is("secret")),
            (&format!("{again}/state"), is("standing")),
        ],
    );
}

#[test]
fn a_calendar_s_link_is_declared_before_its_card_and_cleared_before_it_is_dropped() {
    let store = Arc::new(DeclaredStore::new());
    let declared = Arc::clone(&store);
    let s = scene("declared", move |world| {
        world.served(move |server| {
            server.settings(SettingsFixture {
                edits: edits(&scratch("declared")) as _,
                secrets: Arc::clone(&declared) as _,
                declares: Arc::new(declared.declarations.clone()) as _,
                ..SettingsFixture::empty()
            })
        })
    })
    .asking(connect());
    let setup = SETUP.as_str();
    assert!(!store.declares("PLUGIN_ICS_WORK"));

    s.tap(CONNECT, 0, &json!({})).expect(200, &[]);
    assert!(
        store.declares("PLUGIN_ICS_WORK"),
        "declared as it is connected"
    );
    s.read("asked", setup, &[("/proposals/0/act/kind", is("secret"))]);

    let link = "https://outlook.office365.com/owa/calendar/a1b2/c3d4/calendar.ics";
    s.tapped(setup, 0, &json!({ "value": link }), "acted");
    assert_eq!(
        store.recorded.calls(),
        vec![("PLUGIN_ICS_WORK".to_owned(), link.to_owned())]
    );

    s.ask(disconnect(calendar()));
    let after = s.tapped(CONNECT, 1, &json!({}), "acted");
    assert_eq!(
        store.recorded.cleared(),
        ["PLUGIN_ICS_WORK"],
        "cleared while still declared: {after}"
    );
    assert!(!store.declares("PLUGIN_ICS_WORK"), "dropped once cleared");
}

/// Storing a link syncs its plugin once at the tap, not at the next timer, and a refused link
/// syncs nothing.
#[test]
fn a_stored_link_is_checked_at_its_tap() {
    let checks = Arc::new(common::CheckRecorder::default());
    let recorder = Arc::clone(&checks);
    let s = scene("checked", move |world| {
        world.served(move |server| server.checks(recorder))
    })
    .asking(connect());
    let (setup, link) = (SETUP.as_str(), &json!({ "value": LINK }));
    s.tap(CONNECT, 0, &json!({})).expect(200, &[]);

    s.tap(setup, 0, link).expect(200, &[]);
    assert!(
        checks.checked().is_empty(),
        "nothing was stored, so nothing was synced"
    );
    s.tapped(setup, 1, &json!({}), "acted");
    assert!(
        checks.checked().is_empty(),
        "allowing an origin stores no link"
    );
    s.tapped(setup, 0, link, "acted");
    assert_eq!(checks.checked(), ["ics"], "synced once, at the tap");
}

#[test]
fn a_calendar_added_by_hand_is_seen_without_a_restart() {
    let s = scene("byhand", |world| {
        world.served(|server| server.watching(scratch("byhand")))
    })
    .asking(connect());
    let line = || (s.lines(None).into_iter()).find(|line| line["key"] == "credential:ics/home");
    let asked_for =
        || s.standing(|card| card["act"]["label"] == "your Home calendar's secret link");
    assert!(line().is_none(), "nothing is connected yet");
    let hand = plugin_by_hand("release:ics", "credentials = [\"PLUGIN_ICS_HOME\"]\n");
    std::fs::write(&s.path, format!("{}{hand}", s.file())).expect("a hand edit");
    until(|| asked_for() > 0);
    assert!(line().is_some(), "the line is drawn with no restart");
    assert_eq!(asked_for(), 1, "the box asks for the link once");
    // The watcher reads the file every second; two more reads of the unmoved file file nothing.
    std::thread::park_timeout(std::time::Duration::from_millis(2500));
    assert_eq!(asked_for(), 1, "an unmoved file asks nothing more");
}

#[test]
fn a_connect_tap_lets_the_secretary_ask_for_the_new_calendar_link() {
    let propose = r#"{"say": "I will ask for the link.",
        "calls": [{"verb": "propose_act", "args": {
          "act": "secret",
          "name": "PLUGIN_ICS_WORK",
          "why": "The Work calendar needs its link.",
          "sources": "briefing:2026-09-02"
        }}]}"#;
    let script = [
        propose,
        r#"{"say": "That name is not declared yet."}"#,
        propose,
        r#"{"say": "Proposed."}"#,
    ];
    let s = scene("propose-new-link", |world| {
        world.model(common::FakeModel::saying(script))
    })
    .asking(connect());
    let id = common::opened(&s.base, "The calendar");

    let before = common::said(&s.base, &id, "ask for the Work calendar's link");
    check(
        "a name not yet declared",
        &before,
        &[("/proposals", Want::Len(0))],
    );
    s.tapped(CONNECT, 0, &json!({}), "acted");

    let after = common::said(&s.base, &id, "ask again");
    check(
        "the link is asked for",
        &after,
        &[
            ("/proposals", Want::Len(1)),
            ("/proposals/0/act/kind", is("secret")),
            (
                "/proposals/0/act/label",
                is("your Work calendar's secret link"),
            ),
        ],
    );
}

/// Its source is the round asked in, which the model does not name, and a second in the same
/// conversation is filed too, since neither answer reads anything from outside the round.
#[test]
fn a_connect_in_the_owners_words_is_filed_on_the_first_try() {
    let connect = |label: &str| {
        format!(
            r#"{{"say": "I will ask to add it.", "calls": [{{"verb": "propose_act", "args": {{
              "act": "connect", "template": "ics", "params": ["{label}"],
              "why": "Ada asked to add the {label} calendar.", "sources": ""}}}}]}}"#
        )
    };
    let script = [
        connect("Work"),
        r#"{"say": "Proposed."}"#.to_owned(),
        r#"{"say": "Asked.", "calls": [{"verb": "propose_act", "args": {
          "act": "connect", "template": "no-such-template", "params": [],
          "why": "a mistake", "sources": ""}}]}"#
            .to_owned(),
        r#"{"say": "That was refused."}"#.to_owned(),
        connect("Family"),
        r#"{"say": "Proposed."}"#.to_owned(),
    ];
    let s = scene("connect-first-try", |world| {
        world.model(common::FakeModel::saying_owned(script))
    });
    let id = common::opened(&s.base, "Calendars");

    let first = common::said(&s.base, &id, "add my Work calendar");
    check(
        "filed on the first try",
        &first,
        &[
            ("/proposals", Want::Len(1)),
            ("/proposals/0/sources", is(json!([format!("round:{id}/0")]))),
        ],
    );
    common::said(&s.base, &id, "add something");
    let second = common::said(&s.base, &id, "add my Family calendar too");
    check("a second connect", &second, &[("/proposals", Want::Len(2))]);
}

#[test]
fn connecting_twice_writes_once_and_removing_takes_out_what_it_wrote() {
    let s = plain("twice").asking(connect());
    s.tap(CONNECT, 0, &json!({})).expect(200, &[]);
    let once = s.file();
    s.ask(connect());
    s.tap(CONNECT, 1, &json!({})).expect(
        200,
        &[
            ("/proposals/1/state", is("failed")),
            ("", has("already connected")),
        ],
    );
    assert_eq!(s.file(), once);

    s.ask(disconnect(calendar()));
    s.tapped(CONNECT, 2, &json!({}), "acted");
    assert!(s.file().starts_with(INSTANCE), "{}", s.file());
    s.file_is([has("name = \"ics\""), lacks("credentials")]);
}

/// A calendar's removal has no wider yes, and a tap claiming one is refused before anything runs.
#[test]
fn only_a_mail_account_s_removal_may_delete_its_mail() {
    let s = plain("mail").asking(disconnect(lieer()));
    s.read(
        "the card asks for always",
        CONNECT,
        &[("/proposals/0/card/answers/1/asks", is("always"))],
    );
    s.tap(CONNECT, 0, &json!({ "always": true })).expect(
        200,
        &[
            ("/proposals/0/state", is("acted")),
            // The test's server keeps no mail, and the outcome says so rather than claiming a delete.
            ("", has("this server keeps no mail")),
        ],
    );
    s.file_is([has("accounts = []")]);

    let removed = plain("mail-calendar").asking(disconnect(calendar()));
    removed
        .tap(CONNECT, 0, &json!({ "always": true }))
        .expect(200, &[("/proposals/0/state", is("failed"))]);
}

#[test]
fn a_tap_naming_two_answers_is_refused_and_the_card_stands() {
    let s = plain("two-answers").asking(disconnect(lieer()));
    let before = s.file();
    let endorsement = json!({
        "key": suzatary_connect::cast::keys::root().as_str(),
        "signature": "00".repeat(64),
    });
    for body in [
        json!({ "always": true, "value": "a value" }),
        json!({ "value": "a value", "endorsement": endorsement }),
        json!({ "always": true, "endorsement": endorsement }),
    ] {
        s.tap(CONNECT, 0, &body).expect(400, &[]);
        assert_eq!(s.file(), before);
    }
    s.tapped(CONNECT, 0, &json!({ "always": true }), "acted");
}

/// Each paste is the owner asking, so the box's card has an episode, never a final no.
#[test]
fn a_dismissed_grant_is_asked_again_when_the_link_is_pasted_again() {
    let s = plain("regrant").asking(connect());
    let (setup, link) = (SETUP.as_str(), &json!({ "value": LINK }));
    s.tap(CONNECT, 0, &json!({})).expect(200, &[]);
    s.tap(setup, 0, link)
        .expect(200, &[("/proposals/1/act/kind", is("grant"))]);
    s.dismiss(setup, 1, "not that calendar")
        .expect(200, &[("/proposals/1/state", is("dismissed"))]);

    s.tap(setup, 0, link).expect(
        200,
        &[
            ("/proposals/2/act/kind", is("grant")),
            ("/proposals/2/act/origin", is("https://cal.example.test")),
            ("/proposals/2/state", is("standing")),
        ],
    );
}

#[test]
fn an_account_connected_again_is_asked_for_its_sign_in_again() {
    let s = plain("resign").asking(Act::Connect {
        connection: microsoft(),
    });
    let setup = SETUP.as_str();
    s.tap(CONNECT, 0, &json!({})).expect(200, &[]);
    s.dismiss(setup, 0, "later")
        .expect(200, &[("/proposals/0/state", is("dismissed"))]);

    s.ask(disconnect(microsoft()));
    s.tap(CONNECT, 1, &json!({})).expect(200, &[]);
    s.ask(Act::Connect {
        connection: microsoft(),
    });
    s.tap(CONNECT, 2, &json!({})).expect(200, &[]);
    s.read(
        "the sign-in is asked for again",
        setup,
        &[
            ("/proposals", Want::Len(2)),
            ("/proposals/1/act/kind", is("auth")),
            ("/proposals/1/state", is("standing")),
        ],
    );
}

#[test]
fn a_link_in_the_clear_is_refused_before_any_grant() {
    let s = plain("clear").asking(connect());
    s.tap(CONNECT, 0, &json!({})).expect(200, &[]);
    let clear = json!({ "value": "http://cal.example.test/private-7f3a9c/basic.ics" });
    s.tap(SETUP.as_str(), 0, &clear).expect(
        200,
        &[
            ("/proposals/0/state", is("failed")),
            ("/proposals", Want::Len(1)),
        ],
    );
    assert!(s.secrets.calls().is_empty(), "nothing was stored");
}

#[test]
fn a_google_calendar_s_link_asks_for_its_google_account() {
    let s = plain("google").asking(connect());
    let setup = SETUP.as_str();
    s.tap(CONNECT, 0, &json!({})).expect(200, &[]);
    let google = |id: &str| json!({ "value": format!("https://calendar.google.com/calendar/ical/{id}/private-7f3a9c/basic.ics") });
    s.tap(setup, 0, &google("c_1f2e%40group.calendar.google.com"))
        .expect(
            200,
            &[
                ("/proposals/0/state", is("failed")),
                ("/proposals", Want::Len(1)),
            ],
        );
    for (account, card) in [("ada", 1), ("bea", 2)] {
        let at = format!("/proposals/{card}/act");
        s.tap(setup, 0, &google(&format!("{account}%40example.test")))
            .expect(
                200,
                &[
                    ("/proposals/0/state", is("failed")),
                    (&format!("{at}/kind"), is("connect")),
                    (
                        &format!("{at}/connection"),
                        has(&format!("{account}@example.test")),
                    ),
                ],
            );
    }
    assert!(s.secrets.calls().is_empty(), "nothing was stored");

    // The tap writes nothing: lieer reads the account until its sign-in with Google is kept and
    // has read its mail (`google::a_lieer_account_moves_onto_the_sign_in_only_once_its_grant_reads_its_mail`).
    let before = s.file();
    s.tapped(setup, 1, &json!({}), "acted");
    assert_eq!(s.file(), before, "the instance file is as it was");
}

#[test]
fn a_connect_card_names_the_origins_its_plugin_may_reach_now() {
    let s = plain("reach").asking(Act::Connect {
        connection: calendar_named("Travel"),
    });
    let reach = "/proposals/0/act/reach";
    s.read(
        "the template's own origin",
        CONNECT,
        &[(reach, is(json!(["https://outlook.office365.com"])))],
    );
    let hand = plugin_by_hand("data:plugins/mine", "");
    std::fs::write(&s.path, format!("{INSTANCE}{hand}")).expect("the plugin declared by hand");
    s.get(
        "drawn",
        &format!("/api/secretary/conversations/{CONNECT}/drawn?indices=0"),
    )
    .expect(
        200,
        &[(reach, is(json!(["https://calendar.example.test"])))],
    );
}

#[test]
fn removing_a_microsoft_account_forgets_its_sign_in() {
    let tokens = common::scratch("connections-grants");
    std::fs::create_dir_all(&tokens).expect("a token directory");
    let (grant, other) = (
        tokens.join("bo-at-example-test.json"),
        tokens.join("ada-at-example-test.json"),
    );
    let store = tokens.clone();
    let s = scene("grants", move |world| {
        world.served(move |server| server.grants(suzatary_io_mail::oauth::TokenStore::new(store)))
    })
    .asking(Act::Connect {
        connection: microsoft(),
    });
    s.tap(CONNECT, 0, &json!({})).expect(200, &[]);
    std::fs::write(&grant, "{}").expect("a grant");
    std::fs::write(&other, "{}").expect("another account's grant");
    s.ask(disconnect(microsoft()));
    s.read(
        "the card names what it forgets",
        CONNECT,
        &[(
            "/proposals/1/act/forgets",
            is(json!(["its sign-in to read and send mail"])),
        )],
    );
    s.tap(CONNECT, 1, &json!({})).expect(
        200,
        &[
            ("/proposals/1/state", is("acted")),
            ("", has("forgot its sign-in")),
        ],
    );
    assert!(!grant.exists(), "its grants are deleted");
    assert!(other.exists(), "another account's are not");
}

#[test]
fn a_link_is_refused_while_the_instance_file_does_not_read() {
    let s = plain("unread").asking(connect());
    s.tap(CONNECT, 0, &json!({})).expect(200, &[]);
    std::fs::write(&s.path, "this is not an instance file").expect("broken");
    s.tap(SETUP.as_str(), 0, &json!({ "value": LINK }))
        .expect(200, &[("/proposals/0/state", is("failed"))]);
    assert!(s.secrets.calls().is_empty(), "nothing was stored");
}

fn pushing(tag: &str, origin: Option<&'static str>) -> Scene {
    scene(tag, move |world| {
        world.served_over(move |fakes, server| {
            if let Some(url) = origin {
                std::fs::create_dir_all(fakes.root.join(".git")).expect("a git directory");
                std::fs::write(
                    fakes.root.join(".git/config"),
                    format!("[remote \"origin\"]\n\turl = {url}\n"),
                )
                .expect("a git configuration");
            }
            // The identity swaps the held GitHub tokens away, so the push token is the box's to ask for.
            server.effects(|effects| effects).settings_names(
                suzatary_connect::settings::Settables::of_deployment(
                    suzatary_io_model::model::TOKEN,
                    std::iter::empty(),
                    None,
                    (&[], &[]),
                    &suzatary_services::repos::Declared::default(),
                ),
            )
        })
    })
    .asking(connect())
}

fn push_token_card(s: &Scene) -> Option<Value> {
    let label = suzatary_connect::settings::Help::label(
        suzatary_connect::settings::DATA_PUSH_TOKEN,
        suzatary_services::plugin::Release::none(),
    );
    common::reading(&s.base, SETUP.as_str(), &[])["proposals"]
        .as_array()
        .expect("proposals")
        .iter()
        .find(|card| card["act"]["label"] == label)
        .cloned()
}

/// A tap that moves the instance file derives the settable names with the function the server
/// started with, so the push token, which no connection declares, stays settable.
#[test]
fn a_connect_tap_leaves_the_push_token_settable_and_owed() {
    let s = pushing("pushtoken", Some("https://github.com/ada/data.git"));
    s.tap(CONNECT, 0, &json!({})).expect(200, &[]);
    let owed = push_token_card(&s).expect("the push token's card");
    assert_eq!(owed["state"], "standing", "{owed}");
}

#[test]
fn a_repository_pushing_nowhere_is_asked_for_no_push_token() {
    for (tag, origin) in [
        ("pushnowhere", None),
        ("pushforge", Some("git@forge.example.test:ada/data.git")),
    ] {
        let s = pushing(tag, origin);
        s.tap(CONNECT, 0, &json!({})).expect(200, &[]);
        assert_eq!(push_token_card(&s), None, "{tag}");
    }
}

/// The tap begins its device flow against the instance file as it reads now, though the server
/// started before the account was there.
#[test]
fn a_new_microsoft_account_is_asked_for_its_sign_in() {
    let oauth = common::ScriptedOauth::new(vec![
        Ok(common::answered(common::ScriptedOauth::device_code(
            "WXYZ-1234",
            1,
            900,
        ))),
        Ok(common::answered(json!({"error": "authorization_pending"}))),
        Ok(common::answered(common::ScriptedOauth::granted(
            "refresh-for-bo",
        ))),
    ]);
    let s = scene("signin", move |world| {
        world.served_over(move |fakes, server| {
            server.real_acts_over_instance(
                "connections-signin",
                common::again(&fakes.conversations),
                oauth,
            )
        })
    })
    .asking(Act::Connect {
        connection: microsoft(),
    });
    let setup = SETUP.as_str();
    s.tap(CONNECT, 0, &json!({})).expect(200, &[]);
    s.file_is([has("sent_folder = \"Sent\"")]);
    s.read(
        "the sign-in card",
        setup,
        &[
            ("/proposals/0/act/kind", is("auth")),
            ("/proposals/0/act/account", is("bo@example.test")),
        ],
    );

    let signing = s
        .tap(setup, 0, &json!({}))
        .expect(200, &[("/proposals/0/state", is("started"))])
        .body;
    let announced = signing["turns"]
        .as_array()
        .and_then(|turns| turns.iter().rev().find(|turn| turn["who"] == "box"))
        .and_then(|turn| turn["text"].as_str())
        .expect("the flow's announced turn");
    check(
        "the flow's announcement",
        &signing,
        &[
            ("/proposals/0/announced", is(announced)),
            ("/proposals/0/announced", has("WXYZ-1234")),
            ("/proposals/0/announced", has("bo@example.test")),
        ],
    );
    let granted = common::poll_conversation(&s.base, setup, |body| {
        body["proposals"][0]["state"] != "started"
    });
    assert_eq!(
        granted["proposals"][0]["announced"],
        Value::Null,
        "once the flow ends the card says nothing more of it: {granted}"
    );
}

#[test]
fn a_connected_channel_is_on_the_overview_with_no_restart() {
    let s = plain("channel").asking(Act::Connect {
        connection: Connection::parse("ntfy", &[]).expect("a channel"),
    });
    let names_ntfy = || {
        (s.lines(Some("notifications")).iter())
            .any(|line| line["key"].as_str().is_some_and(|key| key.contains("ntfy")))
    };
    assert!(!names_ntfy());
    s.tap(CONNECT, 0, &json!({})).expect(200, &[]);
    s.file_is([has("\"ntfy\"")]);
    assert!(names_ntfy(), "{:?}", s.lines(Some("notifications")));
}

const PROPOSE_WORK: &str = r#"{"say": "I will ask.",
    "calls": [{"verb": "propose_act", "args": {
      "act": "connect",
      "template": "ics",
      "params": ["Work"],
      "why": "Ada asked to add her Work calendar.",
      "sources": "briefing:2026-09-02"
    }}]}"#;

fn proposing(payload: &Value) -> Value {
    payload["turns"]
        .as_array()
        .expect("turns")
        .iter()
        .rev()
        .find(|turn| turn["who"] == "verb" && turn["verb"] == "propose_act")
        .cloned()
        .unwrap_or_else(|| panic!("the verb's turn: {payload}"))
}

/// Nothing is written until the owner taps, and the same calendar asked again is refused, since
/// the file already holds it.
#[test]
fn the_secretary_files_a_connect_card_and_the_tap_adds_the_calendar() {
    let script = [
        PROPOSE_WORK,
        r#"{"say": "Proposed."}"#,
        PROPOSE_WORK,
        r#"{"say": "It is already there."}"#,
    ];
    let s = scene("secretary-connect", |world| {
        world.model(common::FakeModel::saying(script))
    });
    let id = common::opened(&s.base, "Setup");
    let payload = common::said(&s.base, &id, "add my Work calendar");
    check(
        "the secretary proposes",
        &payload,
        &[("/proposals/0/act/kind", is("connect"))],
    );
    s.file_is([lacks("PLUGIN_ICS_WORK")]);

    s.tapped(&id, 0, &json!({}), "acted");
    s.file_is([has("credentials = [\"PLUGIN_ICS_WORK\"]")]);
    s.read(
        "the box asks for the link",
        SETUP.as_str(),
        &[
            ("/proposals/0/act/kind", is("secret")),
            (
                "/proposals/0/act/label",
                is("your Work calendar's secret link"),
            ),
        ],
    );

    // A round of its own, since a round holding an earlier proposal's answer proposes none.
    let fresh = common::opened(&s.base, "Setup");
    let again = common::said(&s.base, &fresh, "add my Work calendar again");
    let refused = proposing(&again);
    check(
        "the same calendar again",
        &refused,
        &[
            ("/outcome/is", is("refused")),
            ("/text", has("already connected")),
        ],
    );
    check("no second card", &again, &[("/proposals", Want::Len(0))]);
}

/// A card proposed after mail was read is filed and marked, and the tap performs it as it does
/// any Connect card.
#[test]
fn a_round_that_read_mail_files_a_marked_connect_card() {
    let script = [
        r#"{"say": "", "calls": [{"verb": "search", "args": {"query": "calendar"}}]}"#,
        PROPOSE_WORK,
        r#"{"say": "Proposed."}"#,
    ];
    let s = scene("secretary-connect-tainted", |world| {
        world.model(common::FakeModel::saying(script))
    });
    let id = common::opened(&s.base, "Setup");
    let payload = common::said(&s.base, &id, "what did the calendar mail say?");
    check(
        "the card is marked",
        &payload,
        &[
            ("/proposals", Want::Len(1)),
            ("/proposals/0/act/kind", is("connect")),
            ("/proposals/0/why", has("read outside text")),
        ],
    );
    s.file_is([lacks("PLUGIN_ICS_WORK")]);
    s.tap(&id, 0, &json!({})).expect(200, &[]);
    s.file_is([has("credentials = [\"PLUGIN_ICS_WORK\"]")]);
}

/// A sync that moves an account to `needs_login` files its move card at once, one ring for it; a
/// sync that writes the same standing again rings nothing.
#[test]
fn a_source_failing_files_its_card_without_waiting_for_the_hourly_pass() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use suzatary_health::health::{Failure, Healths, Outcome, SourceKey};

    let heartbeat = suzatary_testkit::this_test().join("health-heartbeat");
    let rings = Arc::new(AtomicUsize::new(0));
    let (watched, counted) = (heartbeat.clone(), Arc::clone(&rings));
    let s = scene("health", move |world| {
        world.served(move |server| server.health_watching(watched, counted))
    });
    let moves = || s.standing(|_| true);
    let syncs = suzatary_io_local::source_health::beside(&heartbeat);
    let account = SourceKey::Mail(
        suzatary_mail::mail::account_email::AccountEmail::new("ada@example.test")
            .expect("an address"),
    );
    let failed = |minute| {
        let at = chrono::NaiveDate::from_ymd_opt(2026, 9, 2)
            .and_then(|day| day.and_hms_opt(11, minute, 0))
            .expect("an instant");
        Healths::one(
            account.clone(),
            at,
            Outcome::Failed(Failure::NeedsLogin),
            "IMAP: not connected",
        )
    };
    let before = moves();
    syncs.join(&failed(0)).expect("a result");
    until(|| moves() > before);
    assert_eq!(rings.load(Ordering::SeqCst), 1, "one ring for the change");
    assert_eq!(moves(), before + 1, "its card is filed with no restart");
    // The watcher looks every second; the same result and a later one of the same class are read
    // and move nothing.
    syncs.join(&failed(0)).expect("the same result");
    syncs.join(&failed(5)).expect("a later result");
    std::thread::park_timeout(std::time::Duration::from_millis(2500));
    assert_eq!(
        rings.load(Ordering::SeqCst),
        1,
        "the same standing rings nothing"
    );
    assert_eq!(moves(), before + 1, "and files nothing more");
}
