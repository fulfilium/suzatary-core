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
sync = "proton"
channel = "proton"
smtp_user = "ada@example.test"
send_addresses = ["ada@example.test"]
inbox_folders = ["Inbox"]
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

fn proton() -> Connection {
    Connection::parse("bridge", &["ada@example.test".to_owned()]).expect("an account")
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
fn a_moved_file_with_no_card_owed_rings_the_overview() {
    let s = scene("ring", |world| {
        world.served(|server| server.watching(scratch("ring")))
    });
    let heard = common::subscribe(&format!("{}/api/overview/events", s.base));
    let frame = || heard.recv_timeout(std::time::Duration::from_secs(10));
    frame().expect("the frame a subscriber begins with");
    // A plugin that names no credential owes no card.
    let hand = plugin_by_hand("release:ics", "");
    std::fs::write(&s.path, format!("{}{hand}", s.file())).expect("a hand edit");
    frame().expect("the page hears the moved file");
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
    let s = plain("mail").asking(disconnect(proton()));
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

/// Deletes the mail and puts a directory where the lines' write lock stands, so the note that
/// follows the delete is refused while every read goes on.
struct DeletesThenJams {
    lock: std::path::PathBuf,
    deleted: std::sync::atomic::AtomicUsize,
}

impl suzatary_mail::mail::cache::Forget for DeletesThenJams {
    fn forget(
        &self,
        account: &suzatary_mail::mail::account::MailAccount,
    ) -> suzatary_mail::mail::cache::Forgot {
        self.deleted
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        std::fs::remove_file(&self.lock).expect("the lock's file");
        std::fs::create_dir(&self.lock).expect("a directory in the lock's place");
        suzatary_mail::mail::cache::Forgot::Deleted {
            folder: account.slug().clone(),
        }
    }
}

/// An effect that ran is not run again because what follows it was refused: the card is answered
/// once, and its outcome says both.
#[test]
fn a_removal_whose_note_is_refused_runs_once_and_is_answered_once() {
    let jams: Arc<std::sync::OnceLock<Arc<DeletesThenJams>>> = Arc::default();
    let set = Arc::clone(&jams);
    let s = scene("jammed", move |world| {
        world.served_over(move |fakes, server| {
            let jam = set.get_or_init(|| {
                Arc::new(DeletesThenJams {
                    lock: fakes.root.join("secretary-lines/lines.lock"),
                    deleted: std::sync::atomic::AtomicUsize::new(0),
                })
            });
            server.forget(Arc::clone(jam) as _)
        })
    })
    .asking(disconnect(proton()));
    s.tap(CONNECT, 0, &json!({ "always": true }));
    let jam = jams.get().expect("the server was started");
    std::fs::remove_dir(&jam.lock).expect("the directory in the lock's place");

    // A second card's tap is a later pass of the executor over the first.
    s.ask(disconnect(calendar()));
    s.tap(CONNECT, 1, &json!({}));
    let read = s.read(
        "the first card keeps its one answer",
        CONNECT,
        &[
            ("/proposals/0/state", is("acted")),
            ("/proposals/0/outcome", has("what follows it failed")),
        ],
    );
    let proposal = read["proposals"][0]["proposal"].as_str().expect("its name");
    let page = common::inbox_page(&s.base, "ada", &common::phone());
    let stand = &page.stands().expect("reads")[proposal];
    assert_eq!(
        stand.said.len() + stand.under.len(),
        2,
        "asked, and answered once"
    );
    assert_eq!(jam.deleted.load(std::sync::atomic::Ordering::SeqCst), 1);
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
fn a_google_calendar_s_link_is_never_stored() {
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
    // This release ships no sign-in for a Google calendar, so a link that names an account, mail
    // here or not, is refused and asks for nothing.
    for account in ["ada%40example.test", "bea%40example.test"] {
        s.tap(setup, 0, &google(account)).expect(
            200,
            &[
                ("/proposals/0/state", is("failed")),
                ("/proposals", Want::Len(1)),
            ],
        );
    }
    assert!(s.secrets.calls().is_empty(), "nothing was stored");
}

#[test]
fn a_connect_card_names_the_origins_its_plugin_may_reach_now() {
    let s = plain("reach").asking(Act::Connect {
        connection: calendar_named("Travel"),
    });
    let reach = "/proposals/0/act/reach";
    let drawn_reach = "/answers/0/cards/proposals/0/row/act/reach";
    s.read(
        "the template's own origin",
        CONNECT,
        &[(reach, is(json!(["https://outlook.office365.com"])))],
    );
    let hand = plugin_by_hand("data:plugins/mine", "");
    std::fs::write(&s.path, format!("{INSTANCE}{hand}")).expect("the plugin declared by hand");
    s.get("drawn", &format!("/api/secretary/drawn?of={CONNECT}:0"))
        .expect(
            200,
            &[(drawn_reach, is(json!(["https://calendar.example.test"])))],
        );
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
                    None,
                    &[],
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
