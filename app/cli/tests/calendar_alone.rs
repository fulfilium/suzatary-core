//! A Google calendar signed in on its own, beside mail that is Proton's or Gmail's: its cards
//! over a real server, a scratch instance file and a scripted provider.

use crate::common;
use common::scene::{Live, World, check, has, is, lacks, text};

use std::sync::Arc;

use common::{SecretRecorder, SettingsFixture};
use serde_json::{Value, json};
use suzatary_base::capability::Secret;
use suzatary_base::conversation_id::SETUP;
use suzatary_connect::connect::{Connection, ICS_BUNDLE};
use suzatary_connect::secrets::{CodeGrant, MailGrants, SecretState, Secrets};
use suzatary_connect::settings::Settable;
use suzatary_health::health::plugin::PluginName;
use suzatary_inbox::secretary::acts::Act;
use suzatary_io_access::http::{Resp, Scripted};
use suzatary_io_access::secrets::{Resolves, SecretError};
use suzatary_mail::mail::account::MailAccount;
use suzatary_plugin::{Effects, Keeps, Rotated, Wall};
use suzatary_services::plugin::{
    Bundle, Headers, Manifest, Pin, Release, Shipped, Whence, World as Plugged,
};

const ADA: &str = "ada@example.test";

const READONLY: &str = "https://www.googleapis.com/auth/calendar.readonly";

const GOOGLE_CALENDAR: &str = include_str!("support/googlecalendar.toml");

const INSTANCE: &str = r#"# Ada's box, a scratch copy.
repo = "/tmp/suzatary-calendar-alone"
data = "/tmp/suzatary-calendar-alone"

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
last_sync = "/tmp/suzatary-calendar-alone-last-sync.json"
heartbeat = ".local/state/triage-heartbeat"

"#;

const PROTON: &str = r#"
[[mail.accounts]]
email = "ada@example.test"
subdir = "ada-at-example-test"
sync = "proton"
channel = "proton"
smtp_user = "ada@example.test"
send_addresses = ["ada@example.test"]
inbox_folders = ["Inbox"]
"#;

/// Ada's mail read through Gmail, whose sign-in asks Google for mail alone.
const GMAIL: &str = r#"
[[mail.accounts]]
email = "ada@example.test"
subdir = "ada-at-example-test"
sync = "plugin"
plugin = "gmail"
inbox_folders = ["INBOX"]

[[plugins]]
name = "gmail"
from = "data:plugins/gmail"
component = "sha256:0000000000000000000000000000000000000000000000000000000000000000"
schema = "sha256:1111111111111111111111111111111111111111111111111111111111111111"
origins = ["https://gmail.googleapis.com"]

[[plugins.grants]]
name = "PLUGIN_GMAIL_ACCOUNT"
purpose = ["read", "send"]
parts = ["mail"]
origin = "https://gmail.googleapis.com"
paths = ["/gmail/v1/"]
[plugins.grants.flow]
kind = "auth-code"
authorize = "https://auth.example.test/authorize"
token = "https://auth.example.test/token"
client-id = "PLUGIN_GMAIL_CLIENT_ID"
client-secret = "PLUGIN_GMAIL_CLIENT_SECRET"
parts = [{ name = "mail", sentence = "its mail", scopes = ["https://www.googleapis.com/auth/gmail.modify"] }]
"#;

/// A table written by hand that adds events, through the grant of [`GMAIL`]'s mail.
const INSERTS: &str = r#"
[[plugins]]
name = "googlecalendarinsert"
from = "data:plugins/googlecalendarinsert"
component = "sha256:0000000000000000000000000000000000000000000000000000000000000000"
schema = "sha256:1111111111111111111111111111111111111111111111111111111111111111"
origins = ["https://www.googleapis.com"]

[[plugins.grants]]
name = "PLUGIN_GMAIL_ACCOUNT"
purpose = ["send"]
parts = ["mail"]
origin = "https://www.googleapis.com"
paths = ["/calendar/v3/calendars/"]
"#;

/// The box's secret store: what the cards write, and what a sign-in keeps.
struct Store(Arc<SecretRecorder>);

impl Resolves for Store {
    fn get(&self, name: &str, reason: &str) -> Result<Option<Secret>, SecretError> {
        self.0.get(name, reason)
    }
}

impl Keeps for Store {
    fn keep(&self, rotated: Rotated) -> Result<(), SecretError> {
        self.0
            .hold(rotated.name().as_str(), rotated.value().expose());
        Ok(())
    }
}

impl Secrets for Store {
    fn secret_state(&self, settable: &Settable) -> SecretState {
        self.0.secret_state(settable)
    }

    fn mail_grants(&self, _: &MailAccount) -> MailGrants {
        let set = |name: &str| matches!(self.0.get(name, "a scene"), Ok(Some(_)));
        MailGrants {
            account: CodeGrant {
                held: set("PLUGIN_GOOGLECALENDAR_ACCOUNT"),
                client: if set("PLUGIN_GOOGLECALENDAR_CLIENT_ID")
                    && set("PLUGIN_GOOGLECALENDAR_CLIENT_SECRET")
                {
                    SecretState::Set
                } else {
                    SecretState::Missing
                },
            },
            ..MailGrants::default()
        }
    }
}

fn release() -> Release {
    let bundle: Bundle = toml::from_str(GOOGLE_CALENDAR).expect("the bundle");
    let name = PluginName::known("googlecalendar");
    Release::default().shipping(ICS_BUNDLE).admitting([Shipped {
        pin: Pin::of_nothing(Whence::Release(name)),
        world: Some(Plugged::Source),
        setup: bundle.setup().cloned(),
        does: bundle.does().cloned(),
    }])
}

/// What Google answers a traded code with: a grant of `scope` for `email`.
fn granted(email: &str, scope: &str) -> Resp {
    use base64::Engine as _;
    let claims = json!({ "email": email, "email_verified": true }).to_string();
    let claims = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(claims);
    let body = json!({
        "access_token": "ya29.access", "refresh_token": "1//refresh", "expires_in": 3599,
        "scope": scope, "id_token": format!("e30.{claims}.c2ln"),
    });
    Resp::new(200, body.to_string())
}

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

/// A started server whose provider answers each traded code with the next of `answers`. The
/// GitHub tokens, which every deployment declares, are held, so each card is the calendar's.
fn scene(tag: &str, answers: Vec<Resp>) -> Scene {
    scene_of(tag, answers, World::ada(tag), PROTON)
}

/// [`scene`] served in `world`, for a box whose mail is `mail`.
fn scene_of(tag: &str, answers: Vec<Resp>, world: World, mail: &str) -> Scene {
    let path = suzatary_testkit::this_test().join(format!("calendar-{tag}.toml"));
    std::fs::write(&path, format!("{INSTANCE}{mail}")).expect("a scratch instance");
    let secrets = Arc::new(SecretRecorder::new());
    for name in [
        suzatary_connect::settings::DATA_PUSH_TOKEN,
        suzatary_services::repos::TOKEN,
    ] {
        secrets.hold(name, "held");
    }
    // A mail connected already holds the client its sign-in was made with.
    if mail.starts_with(GMAIL) {
        for name in ["PLUGIN_GMAIL_CLIENT_ID", "PLUGIN_GMAIL_CLIENT_SECRET"] {
            secrets.hold(name, "held");
        }
    }
    let edits = Arc::new(suzatary_cli::instance::InstanceEdits::new(
        path.clone(),
        release(),
    ));
    let store: &'static Store = Box::leak(Box::new(Store(Arc::clone(&secrets))));
    let provider = Effects {
        http: Arc::new(Scripted::answering(answers.into_iter().map(Ok).collect())),
        secrets: Arc::new(Store(Arc::clone(&secrets))),
        wall: Wall::System,
    };
    let (held, declared) = (Arc::clone(&secrets), Arc::clone(&edits));
    let live = world
        .faked(|fakes| fakes.configuration(edits))
        .served_over(move |fakes, server| {
            server
                .effects(|effects| suzatary_server::server::Server {
                    secretary: suzatary_secretary::secretary::Secretary {
                        secrets: store,
                        ..effects.secretary
                    },
                    ..effects
                })
                .settings(SettingsFixture {
                    edits: declared as _,
                    secrets: held as _,
                    ..SettingsFixture::empty()
                })
                .real_acts_over_instance(
                    common::again(&fakes.conversations),
                    common::ScriptedOauth::new(Vec::new()),
                )
                .provided(provider)
        })
        .start();
    Scene {
        live,
        path,
        secrets,
    }
}

impl Scene {
    fn file(&self) -> String {
        std::fs::read_to_string(&self.path).expect("the file")
    }

    /// The setup conversation's standing card of `kind`: its place and its id.
    fn card(&self, kind: &str) -> (usize, String) {
        let read = common::reading(&self.base, SETUP.as_str(), &[]);
        let cards = read["proposals"].as_array().expect("cards");
        cards
            .iter()
            .enumerate()
            .find(|(_, card)| card["state"] == "standing" && card["act"]["kind"] == kind)
            .map_or_else(
                || panic!("no standing {kind} card: {read}"),
                |(at, card)| (at, card["proposal"].as_str().expect("an id").to_owned()),
            )
    }

    fn standing(&self) -> Vec<Value> {
        let read = common::reading(&self.base, SETUP.as_str(), &[]);
        (read["proposals"].as_array().into_iter().flatten())
            .filter(|card| card["state"] == "standing")
            .cloned()
            .collect()
    }

    /// Pastes the client of the sign-in into the cards that ask for it.
    fn given_a_client(&self) {
        for value in ["a-client-id", "a-client-secret"] {
            let (at, _) = self.card("secret");
            self.tapped(SETUP.as_str(), at, &json!({ "value": value }), "acted");
        }
    }

    /// Taps the sign-in card and follows it to the provider: the card's place and the consent's
    /// address.
    fn at_google(&self) -> (usize, String) {
        let (at, card) = self.card("auth_code");
        self.tapped(SETUP.as_str(), at, &json!({}), "started");
        let (status, location) = redirected(&format!("{}/api/oauth/consent/{card}", self.base));
        assert_eq!(status, 303, "{location}");
        (at, location)
    }

    /// Google sends the browser back from the consent at `location`.
    fn returned(&self, location: &str) {
        let state = location
            .split(['?', '&'])
            .find_map(|part| part.strip_prefix("state="))
            .expect("a state");
        let back = format!(
            "{}/api/oauth/callback?state={state}&code=4%2Fcode",
            self.base
        );
        assert_eq!(redirected(&back).0, 303);
    }
}

fn redirected(url: &str) -> (u16, String) {
    let answered = ureq::Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .max_idle_connections(0)
        .build()
        .new_agent()
        .get(url)
        .header("user-agent", "a browser")
        .call()
        .expect("the request completes");
    let location = (answered.headers().get("location"))
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    (answered.status().as_u16(), location)
}

fn connect() -> Act {
    Act::Connect {
        connection: Connection::parse("googlecalendar", &[ADA.to_owned()]).expect("a calendar"),
    }
}

/// An account whose mail's sign-in does not read its Google calendar gets it by one card: the
/// table alone is written, the sign-in asks to read calendars and nothing wider, nothing asks
/// again, and the mail's table stays as it was.
#[test]
fn a_calendar_alone_is_signed_in_by_its_card() {
    for (tag, mail) in [("proton", PROTON), ("gmail", GMAIL)] {
        signed_in_beside(tag, mail);
    }
}

fn signed_in_beside(tag: &str, mail: &str) {
    let s = scene_of(
        tag,
        vec![granted(ADA, &format!("openid email {READONLY}"))],
        World::ada(tag),
        mail,
    );
    let gmails = |file: &str| {
        let file: toml::Table = toml::from_str(file).expect("toml");
        (file.get("plugins").and_then(toml::Value::as_array).cloned())
            .unwrap_or_default()
            .into_iter()
            .filter(|table| table["name"].as_str() == Some("gmail"))
            .collect::<Vec<_>>()
    };
    let before = gmails(&s.file());
    common::asked(&s.fakes, "connect", connect());
    s.tapped("connect", 0, &json!({}), "acted");
    text(
        "the instance file",
        &s.file(),
        [has(&format!("account = \"{ADA}\""))],
    );
    // The component asks for JSON, so the table's sign-in admits the header it sends.
    let file: toml::Table = toml::from_str(&s.file()).expect("toml");
    let table = (file["plugins"].as_array().expect("tables").iter())
        .find(|table| table["name"].as_str() == Some("googlecalendar"))
        .and_then(toml::Value::as_table)
        .expect("the calendar's table")
        .clone();
    let manifest = Manifest::from_table(table).expect("a manifest");
    let accept = ("Accept".to_owned(), "application/json".to_owned());
    Headers::admit(manifest.allowed(), vec![accept]).expect("declared");
    assert_eq!(
        s.file().matches("[[mail.accounts]]").count(),
        1,
        "{}",
        s.file()
    );

    s.given_a_client();
    // The mail's line and the calendar's are one address's: the sign-in is drawn on the calendar's.
    let (at, _) = s.card("auth_code");
    // The card says which of the address's sign-ins it is: its mail is signed in already.
    let card = common::reading(&s.base, SETUP.as_str(), &[])["proposals"][at].to_string();
    assert!(
        card.contains(&format!("The calendar of {ADA} is connected"))
            && card.contains(&format!("Sign in for the calendar of {ADA}")),
        "{card}"
    );
    let drawn = format!("proposal:{}/{at}\"", SETUP.as_str());
    let holds = |group| json!(s.lines(Some(group))).to_string().contains(&drawn);
    assert!(holds("calendar") && !holds("mail"), "{:?}", s.lines(None));
    let (at, location) = s.at_google();
    let asked = location.replace("%3A", ":").replace("%2F", "/");
    assert!(asked.contains(READONLY), "{asked}");
    assert!(
        !asked.contains("gmail") && !asked.contains("calendar.events"),
        "{asked}"
    );
    s.returned(&location);

    s.read(
        "the card is done",
        SETUP.as_str(),
        &[(&format!("/proposals/{at}/state"), is("acted"))],
    );
    assert_eq!(s.standing(), Vec::<Value>::new());
    assert!(
        s.secrets
            .calls()
            .iter()
            .any(|(name, _)| name == "PLUGIN_GOOGLECALENDAR_ACCOUNT"),
        "the grant is kept"
    );

    // Taken out again, the table goes and the mail stays.
    let Act::Connect { connection } = connect() else {
        unreachable!("a connect act")
    };
    common::asked(&s.fakes, "disconnect", Act::Disconnect { connection });
    s.read(
        "the card offers no mail to delete: the address's mail is another connection's",
        "disconnect",
        &[("/proposals/0/act/cached", is("nothing"))],
    );
    s.tapped("disconnect", 0, &json!({}), "acted");
    let file = s.file();
    assert!(!file.contains(&format!("account = \"{ADA}\"")), "{file}");
    assert_eq!(file.matches("[[mail.accounts]]").count(), 1, "{file}");
    assert_eq!(gmails(&file), before, "the mail's table is not touched");
}

/// A grant for another account, or without the calendar, is refused with words that say what to
/// do, and nothing is kept.
#[test]
fn a_wrong_or_narrower_grant_is_kept_nowhere() {
    let answers = [
        (
            "other",
            granted("bea@example.test", &format!("openid email {READONLY}")),
        ),
        ("unticked", granted(ADA, "openid email")),
    ];
    for (tag, answer) in answers {
        let s = scene(tag, vec![answer]);
        common::asked(&s.fakes, "connect", connect());
        s.tapped("connect", 0, &json!({}), "acted");
        s.given_a_client();
        let (at, location) = s.at_google();
        s.returned(&location);
        s.read(
            "the refusal says what to do",
            SETUP.as_str(),
            &[
                (&format!("/proposals/{at}/state"), is("failed")),
                (&format!("/proposals/{at}/outcome"), has("sign-in card")),
            ],
        );
        assert!(
            !s.secrets
                .calls()
                .iter()
                .any(|(name, _)| name == "PLUGIN_GOOGLECALENDAR_ACCOUNT"),
            "nothing is kept"
        );
    }
}

/// A setup card that asks for a link of a Google calendar, as one stands on a box today: the
/// paste stores nothing, takes the link's declaration out, and files the sign-in, so no card asks
/// for a link the box refuses.
#[test]
fn a_pasted_google_link_becomes_a_sign_in_and_the_card_that_asked_goes() {
    for (tag, mail) in [("pasted", PROTON), ("pasted-gmail", GMAIL)] {
        pasted_beside(tag, mail);
    }
}

fn pasted_beside(tag: &str, mail: &str) {
    let s = scene_of(tag, Vec::new(), World::ada(tag), mail);
    let calendar = Connection::parse("ics", &["Work".to_owned()]).expect("a link");
    common::asked(
        &s.fakes,
        "connect",
        Act::Connect {
            connection: calendar,
        },
    );
    s.tapped("connect", 0, &json!({}), "acted");
    let (at, _) = s.card("secret");
    let link =
        "https://calendar.google.com/calendar/ical/ada%40example.test/private-7f3a9c/basic.ics";
    s.tapped(SETUP.as_str(), at, &json!({ "value": link }), "refused");

    assert!(s.secrets.calls().iter().all(|(_, value)| value != link));
    text("the instance file", &s.file(), [lacks("PLUGIN_ICS_WORK")]);
    let read = common::reading(&s.base, SETUP.as_str(), &[]);
    check(
        "the card that asked, just after the paste",
        &read["proposals"][at],
        &[
            ("/state", is("refused")),
            ("/card/answers", is(json!([]))),
            ("/card/fields", is(json!([]))),
        ],
    );
    let standing = s.standing();
    check(
        "the sign-in is offered and nothing else",
        &Value::Array(standing),
        &[
            ("/0/act/kind", is("connect")),
            ("/0/act/connection", is("ada@example.test's calendar")),
        ],
    );
}

/// A paste is the person asking again: the sign-in is offered though an earlier card for it
/// was performed and the calendar disconnected since.
#[test]
fn a_link_pasted_after_a_disconnection_offers_the_sign_in_again() {
    let s = scene("again", Vec::new());
    common::asked(&s.fakes, "connect", connect());
    s.tapped("connect", 0, &json!({}), "acted");
    common::asked(
        &s.fakes,
        "connect",
        Act::Disconnect {
            connection: Connection::parse("googlecalendar", &[ADA.to_owned()]).expect("one"),
        },
    );
    s.tapped("connect", 1, &json!({}), "acted");
    let calendar = Connection::parse("ics", &["Work".to_owned()]).expect("a link");
    common::asked(
        &s.fakes,
        "connect",
        Act::Connect {
            connection: calendar,
        },
    );
    s.tapped("connect", 2, &json!({}), "acted");
    // The two cards of the Google client stand before the link's.
    let link =
        "https://calendar.google.com/calendar/ical/ada%40example.test/private-7f3a9c/basic.ics";
    s.tapped(SETUP.as_str(), 2, &json!({ "value": link }), "refused");

    let (_, _) = s.card("connect");
}

/// The link of a calendar already signed in is taken out by a card, and no second sign-in is
/// offered.
#[test]
fn a_signed_in_calendar_s_link_is_taken_out() {
    let s = scene("retired", Vec::new());
    common::asked(&s.fakes, "connect", connect());
    s.tapped("connect", 0, &json!({}), "acted");
    let calendar = Connection::parse("ics", &["Work".to_owned()]).expect("a link");
    common::asked(
        &s.fakes,
        "connect",
        Act::Connect {
            connection: calendar,
        },
    );
    s.tapped("connect", 1, &json!({}), "acted");
    // The two cards of the Google client stand before the link's.
    let link =
        "https://calendar.google.com/calendar/ical/ada%40example.test/private-7f3a9c/basic.ics";
    s.tapped(SETUP.as_str(), 2, &json!({ "value": link }), "failed");

    assert!(s.secrets.calls().iter().all(|(_, value)| value != link));
    let standing = s.standing();
    assert!(
        standing
            .iter()
            .any(|card| card["act"]["kind"] == "disconnect"),
        "{standing:?}"
    );
    assert!(
        standing.iter().all(|card| card["act"]["kind"] != "connect"),
        "{standing:?}"
    );
}

/// A calendar signed in on its own is read only, so an event for it is refused in words that say
/// where to add it, and no card is filed; where a table adds events for the account, it is filed.
#[test]
fn an_event_is_refused_for_a_calendar_the_box_only_reads() {
    let refused = asked_for_an_event("reads-only", PROTON);
    check(
        "the verb says why, and files nothing",
        &refused,
        &[("/proposals", is(json!([])))],
    );
    assert!(
        refused
            .to_string()
            .contains("has no permission to add to it"),
        "{refused}"
    );
    check(
        "a table that inserts still inserts",
        &asked_for_an_event("inserts", &format!("{GMAIL}{INSERTS}")),
        &[("/proposals/0/act/kind", is("calendar_event"))],
    );
}

/// The conversation once an event is asked for the calendar signed in beside `mail`.
fn asked_for_an_event(tag: &str, mail: &str) -> Value {
    let event = json!({
        "act": "calendar_event", "account": ADA, "provider": "google", "title": "Dentist",
        "start": "2026-10-20T14:00:00Z", "end": "2026-10-20T14:45:00Z",
        "why": "Ada asked for it", "sources": "briefing:2026-09-02",
    });
    let model = common::FakeModel::saying_owned([
        json!({ "say": "One moment.", "calls": [{ "verb": "propose_act", "args": event }] })
            .to_string(),
        json!({ "say": "Add it in Google Calendar." }).to_string(),
    ]);
    // The box lists the instance's mail account, as the deployed one does.
    let mailbox = common::FakeMailbox::new().with_accounts(vec![ADA.to_owned()]);
    let world = World::ada(tag)
        .model(model)
        .faked(|fakes| fakes.mailbox(mailbox));
    let s = scene_of(tag, Vec::new(), world, mail);
    common::asked(&s.fakes, "connect", connect());
    s.tapped("connect", 0, &json!({}), "acted");

    let id = common::opened(&s.base, "The dentist");
    common::said(&s.base, &id, "put the dentist in my calendar")
}
