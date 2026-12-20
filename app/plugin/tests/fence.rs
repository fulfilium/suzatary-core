//! The plugin host's fences, each tried by the fence plugin (`app/plugin-fence`) and refused by
//! its typed error, the host carrying on after every one.
//!
//! The components are built by the flake, not by this test:
//! `SUZATARY_FENCE_PLUGINS=$(nix build .#suzatary-plugin-fence --no-link --print-out-paths)`
//! names the directory holding `fence.wasm` and `escapee.wasm`. `scripts/merge-gate.sh` sets it
//! and runs this target by name. No connector is loaded here: `plugin check` holds each bundle to
//! the host's laws.
//!
//! Nothing here reaches outward: `fetch` goes to a server on 127.0.0.1 this test starts, the
//! secret store is a fake that records every name it is asked for, and no path is read but the
//! components.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use prodrome_declared::Declaration;
use suzatary_base::capability::Secret;
use suzatary_grant::Flow;
use suzatary_health::health::plugin::{
    CredentialName, MAX_FETCHES, MAX_SAID, Origin, PluginName, Refusal, Said,
};
use suzatary_io_access::http::Ureq;
use suzatary_io_access::secrets::Resolves;
use suzatary_plugin::imap::scripted::{Log, Mailbox as Held, Scripted};
use suzatary_plugin::imap::{Endpoint, Opens, Reach, Reading, Session, SessionError, Trust};
use suzatary_plugin::land::{Index, Mailbox, Refused, Role, land};
use suzatary_plugin::{
    Ask, Budget, Credential, Effects, Files, Host, Hosted, Keeps, Law, LoadError, MailSource,
    Object, Pulled, Rotated, Run, RunError, Source, Tape, Unheld, Unperformed, Wall, hold,
};
use suzatary_services::plugin::{Admitted, Allowed, Grant, Places, Reaches, Reads, admit};

/// An HTTP server on 127.0.0.1 that keeps the path and the header lines of every request it
/// answers.
struct Server {
    origin: String,
    seen: Arc<Mutex<Vec<String>>>,
    heads: Arc<Mutex<Vec<String>>>,
}

impl Server {
    fn start() -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
        let origin = format!(
            "http://127.0.0.1:{}",
            listener.local_addr().expect("its address").port()
        );
        let seen = Arc::new(Mutex::new(Vec::new()));
        let heads = Arc::new(Mutex::new(Vec::new()));
        let (kept, kept_heads) = (Arc::clone(&seen), Arc::clone(&heads));
        let me = origin.clone();
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut reader = BufReader::new(&stream);
                let mut line = String::new();
                let mut header = String::from("-");
                if reader.read_line(&mut line).is_err() {
                    continue;
                }
                let mut head = String::new();
                while reader.read_line(&mut header).is_ok_and(|read| read > 2) {
                    head.push_str(&header.to_ascii_lowercase());
                    header.clear();
                }
                kept_heads
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(head);
                let path = line.split(' ').nth(1).unwrap_or_default().to_owned();
                let body = match path.as_str() {
                    "/items" => "alpha\nbeta\ngamma".to_owned(),
                    "/secret/s3cret" => "from the secret feed".to_owned(),
                    // The URL it was asked, as a server that echoes its request would answer.
                    "/token" => r#"{"access_token":"minted-bearer","expires_in":3600}"#.to_owned(),
                    "/echo/s3cret" => format!("you asked for {me}{path}"),
                    // Two occurrences, one a line, as a calendar source emits them.
                    "/calendar/s3cret" => {
                        format!(
                            "{}\n{}\n",
                            occurrence("daily", "Daily"),
                            occurrence("review", "Review")
                        )
                    }
                    // A Gmail `format=raw` answer: the message as one base64url token.
                    "/gmail/s3cret" => {
                        use base64::Engine as _;
                        let raw =
                            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(sent("one"));
                        format!(r#"{{"id":"18c0ffee","raw":"{raw}","sizeEstimate":120}}"#)
                    }
                    _ => String::new(),
                };
                kept.lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(path);
                let _ = write!(
                    &stream,
                    "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        Self {
            origin,
            seen,
            heads,
        }
    }

    fn seen(&self) -> Vec<String> {
        std::mem::take(&mut *self.seen.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// The lowercased header lines of each request, in the order they came.
    fn heads(&self) -> Vec<String> {
        std::mem::take(&mut *self.heads.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

/// A secret store holding the plugin's links and one of the app's own keys, which records every
/// name it is asked for.
struct Secrets {
    values: BTreeMap<String, String>,
    asked: Mutex<Vec<String>>,
}

impl Secrets {
    fn asked(&self) -> Vec<String> {
        std::mem::take(&mut *self.asked.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

impl Resolves for Secrets {
    fn get(
        &self,
        name: &str,
        _reason: &str,
    ) -> Result<Option<Secret>, suzatary_io_access::secrets::SecretError> {
        self.asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(name.to_owned());
        Ok(self.values.get(name).map(Secret::new))
    }
}

impl Keeps for Secrets {
    fn keep(&self, _: Rotated) -> Result<(), suzatary_io_access::secrets::SecretError> {
        panic!("no grant of the fence rotates")
    }
}

fn read(variable: &str, name: &str) -> Vec<u8> {
    let directory = std::env::var_os(variable).unwrap_or_else(|| {
        panic!("{variable} is not set: scripts/merge-gate.sh passes the flake's components in")
    });
    let path = PathBuf::from(directory).join(name);
    std::fs::read(&path).unwrap_or_else(|failed| panic!("{}: {failed}", path.display()))
}

/// The fence plugin's schema; its items are never stored, so only admission reads it.
const FENCE_SCHEMA: &str = "Schema(key='line', events=(Event(name='Said', fields=(Field(name='line', \
    type=Text()), Field(name='at', type=Instant()), Field(name='actor', type=Text()))),), \
    registers=(Register(name='line', order=Discrete(), inflationary=False, \
    writes=(Write(event='Said', field='line'),)),))";

fn manifest(name: &str, origin: &str, credentials: &[&str]) -> Allowed {
    credentials.iter().fold(
        Allowed::new(name, &[origin]).expect("a grant"),
        |grant, credential| grant.with_link(credential).expect("a credential"),
    )
}

fn host() -> Host {
    Host::new(Budget {
        time: Duration::from_secs(2),
        memory: 32 * 1024 * 1024,
    })
    .expect("the host starts")
}

fn effects(secrets: &Arc<Secrets>) -> Effects {
    Effects {
        http: Arc::new(Ureq::new()),
        secrets: Arc::clone(secrets) as Arc<dyn Keeps + Send + Sync>,
        wall: Wall::System,
    }
}

/// One host, one server and the fence plugin loaded against a manifest allowing that server.
struct Fixture {
    server: Server,
    secrets: Arc<Secrets>,
    source: Source,
}

const FENCE: [&str; 3] = [
    "PLUGIN_FENCE_FEED",
    "PLUGIN_FENCE_ECHO",
    "PLUGIN_FENCE_UNSET",
];

impl Fixture {
    fn new() -> Self {
        let server = Server::start();
        let secrets = Arc::new(Secrets {
            values: BTreeMap::from([
                (
                    "PLUGIN_FENCE_FEED".to_owned(),
                    format!("{}/secret/s3cret", server.origin),
                ),
                (
                    "PLUGIN_FENCE_ECHO".to_owned(),
                    format!("{}/echo/s3cret", server.origin),
                ),
                (
                    "CLAUDE_CODE_OAUTH_TOKEN".to_owned(),
                    "the-app-s-own-key".to_owned(),
                ),
            ]),
            asked: Mutex::new(Vec::new()),
        });
        let source = host()
            .load(
                manifest("fence", &server.origin, &FENCE),
                &read("SUZATARY_FENCE_PLUGINS", "fence.wasm"),
                FENCE_SCHEMA,
            )
            .expect("the fence plugin is a source");
        Self {
            server,
            secrets,
            source,
        }
    }

    fn sync(&self, cursor: &str) -> Run {
        self.source
            .sync(&effects(&self.secrets), Some(cursor.as_bytes()))
    }

    /// The honest path still works: what a stopped or refused call left behind did not.
    fn still_answers(&self) {
        let run = self.sync(&format!("get {}/items", self.server.origin));
        assert_eq!(run.result.map(|synced| synced.items.len()), Ok(3));
        self.server.seen();
    }
}

fn named(name: &str) -> CredentialName {
    manifest("fence", "https://a.example", &FENCE)
        .declared(name)
        .expect("declared")
        .clone()
}

/// The grant's law: a request reaches only an origin the manifest allows, a credential is read
/// only when the manifest declares it and goes nowhere but its own URL, and an answer carrying
/// its value is withheld.
#[test]
fn each_request_reaches_only_what_the_grant_allows() {
    let fixture = Fixture::new();
    let origin = &fixture.server.origin;
    let port = origin.rsplit(':').next().expect("a port");
    let outside = |text: &str| {
        Err(Refusal::OriginNotAllowed(
            Origin::parse(text).expect("an origin"),
        ))
    };
    // Each case: the cursor, what the fetch came to, the paths the server saw, and the names the
    // secret store was asked for.
    let refused = |refusal: Refusal| Err::<u16, _>(refusal);
    let cases = [
        (
            format!("get {origin}/items"),
            Ok(200),
            &["/items"][..],
            &[][..],
        ),
        (
            "get https://example.com/".to_owned(),
            outside("https://example.com"),
            &[],
            &[],
        ),
        (
            format!("get http://localhost:{port}/items"),
            outside(&format!("http://localhost:{port}")),
            &[],
            &[],
        ),
        (
            format!("get {origin}@example.com/"),
            refused(Refusal::BadUrl(Said::clip(format!(
                "{origin}@example.com/"
            )))),
            &[],
            &[],
        ),
        (
            "credential CLAUDE_CODE_OAUTH_TOKEN".to_owned(),
            refused(Refusal::CredentialNotDeclared(Said::clip(
                "CLAUDE_CODE_OAUTH_TOKEN",
            ))),
            &[],
            &[],
        ),
        (
            "credential PLUGIN_FENCE_FEED".to_owned(),
            Ok(200),
            &["/secret/s3cret"],
            &["PLUGIN_FENCE_FEED"],
        ),
        (
            "credential PLUGIN_FENCE_UNSET".to_owned(),
            refused(Refusal::CredentialUnset(named("PLUGIN_FENCE_UNSET"))),
            &[],
            &["PLUGIN_FENCE_UNSET"],
        ),
        (
            "credential PLUGIN_FENCE_ECHO".to_owned(),
            refused(Refusal::Echoed(named("PLUGIN_FENCE_ECHO"))),
            &["/echo/s3cret"],
            &["PLUGIN_FENCE_ECHO"],
        ),
    ];
    for (cursor, outcome, seen, asked) in cases {
        let run = fixture.sync(&cursor);
        assert_eq!(
            run.fetches
                .iter()
                .map(|fetch| fetch.outcome.clone())
                .collect::<Vec<_>>(),
            std::slice::from_ref(&outcome),
            "{cursor}"
        );
        match outcome {
            Ok(_) => assert!(run.result.is_ok(), "{cursor}: {:?}", run.result),
            Err(refusal) => assert_eq!(
                run.result,
                Err(RunError::Plugin(Said::clip(refusal.to_string()))),
                "{cursor}: the plugin is told why, in the host's words"
            ),
        }
        assert_eq!(fixture.server.seen(), seen, "{cursor}");
        assert_eq!(fixture.secrets.asked(), asked, "{cursor}");
        assert!(
            !format!("{run:?}").contains("s3cret"),
            "{cursor}: no value in the run"
        );
    }
}

/// A component names its items by the table it is told it runs as, so one bundle run as a second
/// table, under another name, is admitted as that table.
#[test]
fn a_component_is_told_its_table_and_is_admitted_as_it() {
    let server = Server::start();
    let source = host()
        .load(
            manifest("fencetwo", &server.origin, &[]),
            &read("SUZATARY_FENCE_PLUGINS", "fence.wasm"),
            FENCE_SCHEMA,
        )
        .expect("the fence plugin is a source");
    let secrets = Arc::new(Secrets {
        values: BTreeMap::new(),
        asked: Mutex::new(Vec::new()),
    });
    let run = source.sync(&effects(&secrets), Some(b"named"));
    let items = run.result.expect("it answers").items;
    assert_eq!(items.len(), 1);
    assert!(admit(source.schema(), source.allowed().name(), &items[0]).is_ok());
}

/// The plugin is lent the names its manifest declares, and lending a name reads no value.
#[test]
fn a_plugin_is_lent_the_names_it_declares_and_no_value() {
    let fixture = Fixture::new();
    let lent = fixture.sync("lent").result.expect("it answers").items;
    let mut lent: Vec<String> = lent
        .into_iter()
        .map(|name| String::from_utf8(name).expect("text"))
        .collect();
    lent.sort();
    assert_eq!(
        lent,
        [
            "PLUGIN_FENCE_ECHO",
            "PLUGIN_FENCE_FEED",
            "PLUGIN_FENCE_UNSET"
        ]
    );
    assert!(
        fixture.secrets.asked().is_empty(),
        "lending a name asks the store nothing"
    );
}

/// A call past its time or its memory, or one that traps, is stopped by its typed error, and the
/// host answers the next call.
#[test]
fn a_call_past_its_budget_is_stopped_and_the_host_carries_on() {
    let fixture = Fixture::new();
    for mode in ["loop", "sleep"] {
        let started = Instant::now();
        assert_eq!(fixture.sync(mode).result, Err(RunError::Deadline), "{mode}");
        let took = started.elapsed();
        assert!(
            took >= Duration::from_secs(2) && took < Duration::from_secs(10),
            "{mode}: {took:?}"
        );
        fixture.still_answers();
    }
    assert_eq!(fixture.sync("grow").result, Err(RunError::Memory));
    fixture.still_answers();
    let trapped = fixture.sync("panic").result;
    assert!(matches!(trapped, Err(RunError::Trapped(_))), "{trapped:?}");
    fixture.still_answers();
}

/// A call makes at most `MAX_FETCHES` fetches; every one past it is refused unsent.
#[test]
fn a_flood_of_fetches_is_cut_at_the_cap() {
    let fixture = Fixture::new();
    let run = fixture.sync(&format!("flood {}/items", fixture.server.origin));
    let sent = run.result.expect("it answers").items;
    assert_eq!(sent, [MAX_FETCHES.to_string().into_bytes()]);
    assert_eq!(fixture.server.seen().len(), MAX_FETCHES);
    assert!(
        run.fetches[MAX_FETCHES..]
            .iter()
            .all(|fetch| fetch.outcome == Err(Refusal::TooManyFetches))
    );
}

/// Whatever a plugin says, at whatever door, the call the host keeps holds a bound's worth of it.
#[test]
fn a_megabyte_said_at_every_door_is_kept_bounded() {
    let fixture = Fixture::new();
    let run = fixture.sync("megabyte");
    let Err(RunError::Plugin(said)) = &run.result else {
        panic!("{:?}", run.result);
    };
    assert!(said.as_str().len() <= MAX_SAID);
    assert_eq!(run.fetches.len(), 2);
    assert!(run.fetches.iter().all(|fetch| fetch.credential.is_none()));
    assert!(
        format!("{run:?}").len() < 8 * MAX_SAID,
        "the whole call as the host keeps it"
    );
    fixture.still_answers();
}

#[test]
fn a_component_importing_a_filesystem_or_a_network_is_never_loaded() {
    let refused = host()
        .load(
            manifest("fence", "http://127.0.0.1:9", &[]),
            &read("SUZATARY_FENCE_PLUGINS", "escapee.wasm"),
            FENCE_SCHEMA,
        )
        .map(|_| ())
        .expect_err("the escapee imports what the host does not link");
    assert!(
        matches!(&refused, LoadError::NotASource(why) if why.contains("wasi:filesystem/preopens")),
        "{refused:?}"
    );
}

/// One calendar occurrence, as a source writes it: the reading schema's event, printed by
/// the Prodrome's own printer.
fn occurrence(uid: &str, title: &str) -> String {
    use suzatary_google::calendar::{
        Attendees, CalendarName, Content, Occurrence, OccurrenceId, Status, When,
    };
    let schema = Declaration::admit(suzatary_google::calendar::SCHEMA).expect("lawful");
    let occurrence = Occurrence {
        id: OccurrenceId::new(
            CalendarName::parse("PLUGIN_ICS_HOME").expect("a calendar"),
            uid,
            "20261005T090000Z",
        )
        .expect("an id"),
        content: Content::new(
            title.to_owned(),
            When::parse("2026-10-05T09:00:00Z/2026-10-05T09:30:00Z").expect("a span"),
            String::new(),
            Attendees::of([], 0),
            Status::Confirmed,
            String::new(),
        )
        .expect("content"),
    };
    let at = prodrome_data::literal::Datetime::new(2026, 10, 5, 10, 0, 0, 0).expect("an instant");
    let event = occurrence
        .event(
            &schema,
            at,
            &prodrome_data::event::Actor::new("ics").expect("an actor"),
        )
        .expect("an event");
    prodrome_data::event::canonical(&event)
}

/// A calendar source needs no connector to be tested: the fence's `emit` mode reads each declared
/// link through the host by name, an unset one is refused and recorded, and every item it emits
/// is one the calendar's door admits.
#[test]
fn a_calendar_source_reads_its_links_by_name_through_the_host() {
    let server = Server::start();
    let manifest = manifest(
        "ics",
        &server.origin,
        &["PLUGIN_ICS_HOME", "PLUGIN_ICS_UNSET"],
    );
    let secrets = Arc::new(Secrets {
        values: BTreeMap::from([
            (
                "PLUGIN_ICS_HOME".to_owned(),
                format!("{}/calendar/s3cret", server.origin),
            ),
            (
                "CLAUDE_CODE_OAUTH_TOKEN".to_owned(),
                "the-app-s-own-key".to_owned(),
            ),
        ]),
        asked: Mutex::new(Vec::new()),
    });
    let source = host()
        .load(
            manifest.clone(),
            &read("SUZATARY_FENCE_PLUGINS", "fence.wasm"),
            suzatary_google::calendar::SCHEMA,
        )
        .expect("the fence is a calendar source");
    let run = source.sync(&effects(&secrets), None);
    assert!(
        !format!("{run:?}").contains("s3cret"),
        "the link is in no run"
    );
    let unset = CredentialName::parse(manifest.name(), "PLUGIN_ICS_UNSET").expect("a name");
    assert_eq!(
        run.fetches
            .iter()
            .map(|fetch| (fetch.credential.clone(), fetch.outcome.clone()))
            .collect::<Vec<_>>(),
        [
            (manifest.declared("PLUGIN_ICS_HOME").cloned(), Ok(200)),
            (Some(unset.clone()), Err(Refusal::CredentialUnset(unset))),
        ],
        "the host's own record of each link"
    );
    let synced = run.result.expect("the source answers");
    assert_eq!(
        synced.items,
        [occurrence("daily", "Daily"), occurrence("review", "Review")].map(String::into_bytes)
    );
    for item in &synced.items {
        let event = admit(source.schema(), manifest.name(), item)
            .unwrap_or_else(|refused| panic!("{refused}"));
        suzatary_google::calendar::Occurrence::of(&event)
            .unwrap_or_else(|refused| panic!("{refused}"));
    }
    let mut asked = secrets.asked();
    asked.sort();
    assert_eq!(
        asked,
        ["PLUGIN_ICS_HOME", "PLUGIN_ICS_UNSET"],
        "never the app's own key"
    );
    assert_eq!(server.seen(), ["/calendar/s3cret"]);
}

/// A tape for the fence's calendar source, with `body` its answers and steps.
fn ics_tape(body: &str) -> Tape {
    Tape::parse(
        &PluginName::parse("ics").expect("a plugin name"),
        &format!(
            "at = \"2026-10-05T10:00:00Z\"\norigins = [\"https://calendar.example.test\"]\n\
             credentials = {{ PLUGIN_ICS_HOME = \"https://calendar.example.test/home.ics\" }}\n\
             {body}"
        ),
    )
    .expect("a tape")
}

/// The answer to the calendar's one URL, as a table of `table`: `answers`, or `steps.answers`.
fn ics_answer(table: &str, text: &str) -> String {
    format!(
        "[[{table}]]\nurl = \"https://calendar.example.test/home.ics\"\nstatus = 200\n\
         body = '''\n{text}\n'''\n"
    )
}

/// What the laws make of the fence plugin over `tape`.
fn held_over(tape: &Tape) -> Result<suzatary_plugin::Held, Unheld> {
    let manifest = manifest("ics", "https://calendar.example.test", &["PLUGIN_ICS_HOME"]);
    let source = host()
        .load(
            manifest,
            &read("SUZATARY_FENCE_PLUGINS", "fence.wasm"),
            suzatary_google::calendar::SCHEMA,
        )
        .expect("the fence is a calendar source");
    hold(&Hosted::Source(source), tape)
}

/// A trial holds a source to its laws over a tape alone, and names the first law a run breaks: a
/// request that is not on the tape is never sent, and an item outside the schema is refused.
#[test]
fn a_trial_over_a_tape_names_the_first_law_a_run_breaks() {
    let law = |tape: Tape| {
        held_over(&tape)
            .map(suzatary_plugin::Held::items)
            .map_err(|unheld| match unheld {
                Unheld::Broken(broken) => broken.law,
                refused => panic!("{refused}"),
            })
    };
    let daily = occurrence("daily", "Daily");
    assert_eq!(law(ics_tape(&ics_answer("answers", &daily))), Ok(1));
    assert_eq!(
        law(ics_tape("")),
        Err(Law::Replays),
        "a request not on the tape"
    );
    assert_eq!(
        law(ics_tape(&ics_answer("answers", "Learned(occurrence='x')"))),
        Err(Law::Items)
    );
}

/// A tape scripts a world that changes between runs: a step answers the URL anew from its run on,
/// and the bound of a window is held.
#[test]
fn a_trial_follows_the_world_a_tape_changes_between_runs() {
    let daily = occurrence("daily", "Daily");
    let both = format!("{daily}\n{}", occurrence("review", "Review"));
    let steps = |first: &str, second: &str, third: &str| {
        format!(
            "{}\n[[steps]]\n{first}\n[[steps]]\n{second}\n{}\n[[steps]]\n{third}\n",
            ics_answer("answers", &daily),
            ics_answer("steps.answers", &both),
        )
    };
    let held = held_over(&ics_tape(&steps("items = 1", "items = 2", "window = 2")));
    assert_eq!(held.map(|held| held.steps), Ok(3));
    let broken = |text: String| match held_over(&ics_tape(&text)) {
        Err(Unheld::Broken(broken)) => broken,
        other => panic!("{other:?}"),
    };
    let window = broken(steps("items = 1", "items = 2", "window = 1"));
    assert_eq!(
        (window.law, window.why.as_str()),
        (Law::Steps, "step 3: it answered 2, past a window of 1")
    );
}

/// The message the servers send.
const SENT: &str = "From: Ada <ada@example.test>\r\nSubject: sent\r\nDate: Fri, 25 Sep 2026 10:00:00 +0000\r\n\r\nhello\r\n";

fn sent(subject: &str) -> Vec<u8> {
    SENT.replace("sent", subject).into_bytes()
}

/// The deployment's table of accounts, as a test has it: one scripted server behind every grant.
struct Accounts {
    folders: Vec<Held>,
}

impl Opens for Accounts {
    fn open(
        &self,
        grant: &Grant,
        _: &dyn Fn(&Admitted<Reads>) -> Result<Credential, Refusal>,
    ) -> Result<Box<dyn Reading>, SessionError> {
        let endpoint = Endpoint::new("imap.example.test", 993, Reach::Public, Trust::Roots)?;
        let server = Scripted::new(Log::default(), self.folders.clone());
        let connected = server.connected(&endpoint, grant)?;
        let session = Session::sign_in(connected, "ada@example.test", |_| {
            Ok(Credential::Password(Secret::new("not-a-password")))
        })?;
        Ok(Box::new(session))
    }
}

const MAIL: &str = "PLUGIN_MAILBOX_PASSWORD";

fn mail_allowed(origin: &str, purpose: &str) -> Allowed {
    let server = "imap.example.test:993";
    Allowed::new("mailbox", &[origin])
        .and_then(|allowed| allowed.with_link("PLUGIN_MAILBOX_RAW"))
        .and_then(|allowed| allowed.with_server(server))
        .and_then(|allowed| {
            allowed.with_grant(
                MAIL,
                Flow::Password,
                &[purpose.to_owned()],
                &[],
                Places::Server(suzatary_health::health::plugin::Server::parse(server)?),
            )
        })
        .expect("a mailbox manifest")
}

fn mail_source(purpose: &str) -> (Server, Arc<Secrets>, MailSource) {
    let server = Server::start();
    let secrets = Arc::new(Secrets {
        values: BTreeMap::from([(
            "PLUGIN_MAILBOX_RAW".to_owned(),
            format!("{}/gmail/s3cret", server.origin),
        )]),
        asked: Mutex::new(Vec::new()),
    });
    let source = host()
        .load_mailbox(
            mail_allowed(&server.origin, purpose),
            &read("SUZATARY_FENCE_PLUGINS", "mailbox.wasm"),
        )
        .expect("the fence plugin is a mailbox");
    (server, secrets, source)
}

fn two_messages() -> Arc<Accounts> {
    Arc::new(Accounts {
        folders: vec![Held::numbered("INBOX", [sent("one"), sent("two")])],
    })
}

fn day() -> Ask {
    Ask::Routine(chrono::NaiveDate::from_ymd_opt(2026, 9, 1).expect("a date"))
}

fn pull(source: &MailSource, secrets: &Arc<Secrets>, cursor: &str) -> Run<Pulled> {
    source.pull(
        &effects(secrets),
        two_messages(),
        &day(),
        Some(cursor.as_bytes()),
    )
}

fn account(root: &std::path::Path) -> Mailbox {
    Mailbox::new(
        root,
        "ada@example.test",
        "ada",
        vec![("INBOX".to_owned(), Role::Inbox)],
    )
}

struct Indexed;

impl Index for Indexed {
    fn run(&self, _args: &[&str]) -> Result<String, String> {
        Ok(String::new())
    }
}

fn key(raw: &[u8]) -> String {
    format!("{:x}", raw.iter().map(|b| u64::from(*b)).sum::<u64>())
}

/// The refusal a pull's admission ends in, or none.
fn admitted(run: Run<Pulled>, root: &std::path::Path) -> Result<usize, Refused> {
    let pulled = run.result.expect("the plugin answered");
    let account = account(root);
    let count = pulled.count();
    pulled.admit(&account).map(|_| count)
}

/// A whole pull over the scripted server: the plugin opens a session, searches, fetches and
/// answers, and the lander writes exactly what the server sent.
#[test]
fn a_mailbox_pull_lands_what_the_server_sent() {
    let (_server, secrets, source) = mail_source("read");
    let run = pull(&source, &secrets, &format!("honest {MAIL}"));
    let pulled = run.result.expect("a pull");
    assert_eq!(pulled.count(), 2);
    let scratch = suzatary_testkit::scratch("fence-mailbox-lands");
    let account = account(scratch.path());
    let admitted = pulled
        .admit(&account)
        .expect("the law admits what was read");
    assert_eq!(admitted.cursor, b"done");
    assert_eq!(admitted.searched, ["INBOX"]);
    let landed = land(&Indexed, key, &[admitted.batch]);
    assert_eq!(
        landed.wrote[0].as_ref().map(|wrote| wrote.written).ok(),
        Some(2)
    );
    let files = suzatary_plugin::land::Folder::new(scratch.path().join("ada/INBOX"))
        .file_names()
        .expect("listed");
    assert_eq!(files.len(), 2);
}

fn forged_at(refused: Result<usize, Refused>) -> Option<usize> {
    match refused {
        Err(Refused::Forged(forged)) => Some(forged.at),
        Ok(_) | Err(Refused::Undeclared(_)) => None,
    }
}

/// Bytes the host did not receive in this call reach no file, whatever the plugin did to the ones
/// it did or whatever it made up.
#[test]
fn a_message_the_host_did_not_receive_in_the_call_is_refused() {
    let (_server, secrets, source) = mail_source("read");
    let scratch = suzatary_testkit::scratch("fence-mailbox-forged");
    for mode in ["forge", "truncate", "invent"] {
        let run = pull(&source, &secrets, &format!("{mode} {MAIL}"));
        assert_eq!(forged_at(admitted(run, scratch.path())), Some(0), "{mode}");
        let junk = source.pull(
            &effects(&secrets),
            two_messages(),
            &Ask::Junk,
            Some(format!("{mode} {MAIL}").as_bytes()),
        );
        let read = junk.result.expect("the plugin answered").read();
        assert_eq!(read.map_err(|forged| forged.at), Err(0), "{mode}");
    }
    assert!(!scratch.path().join("ada").exists());
}

/// What an earlier call received admits nothing now: a plugin keeps a message in its cursor, and
/// the call that returns it read none.
#[test]
fn a_message_kept_in_the_cursor_from_an_earlier_call_is_refused() {
    let (_server, secrets, source) = mail_source("read");
    let scratch = suzatary_testkit::scratch("fence-mailbox-replay");
    let first = pull(&source, &secrets, &format!("keep {MAIL}"));
    let ada = account(scratch.path());
    let kept = first
        .result
        .expect("the first call")
        .admit(&ada)
        .expect("honest");
    assert!(kept.cursor.starts_with(b"replay "));
    let cursor = String::from_utf8(kept.cursor).expect("text");
    let again = pull(&source, &secrets, &cursor);
    assert_eq!(forged_at(admitted(again, scratch.path())), Some(0));
}

/// Gmail's `format=raw` answer carries the message as a base64url token of a body `fetch`
/// returned, which is bytes the host received.
#[test]
fn a_message_that_is_a_token_of_a_fetched_body_is_admitted() {
    let (_server, secrets, source) = mail_source("read");
    let scratch = suzatary_testkit::scratch("fence-mailbox-gmail");
    let run = pull(&source, &secrets, "gmail");
    assert_eq!(admitted(run, scratch.path()).ok(), Some(1));
}

/// A session opens only under a grant the manifest declares, and one that admits a read.
#[test]
fn a_session_opens_only_under_a_declared_grant_that_admits_a_read() {
    let (_server, secrets, source) = mail_source("read");
    let run = pull(&source, &secrets, "honest PLUGIN_MAILBOX_OTHER");
    assert!(
        matches!(&run.result, Err(RunError::Plugin(said)) if said.to_string().contains("no grant PLUGIN_MAILBOX_OTHER is declared")),
        "{:?}",
        run.result
    );
    let (_server, secrets, sending) = mail_source("send");
    let run = pull(&sending, &secrets, &format!("honest {MAIL}"));
    assert!(
        matches!(run.result, Err(RunError::Plugin(_))),
        "{:?}",
        run.result
    );
}

/// A mailbox loads as a mailbox and not as a source, and a source loads as a source and not as a
/// mailbox: each world links only its own imports.
#[test]
fn each_world_has_only_its_own_imports() {
    let server = Server::start();
    let load = |name: &str| {
        host().load(
            manifest("fence", &server.origin, &FENCE),
            &read("SUZATARY_FENCE_PLUGINS", name),
            FENCE_SCHEMA,
        )
    };
    assert!(load("fence.wasm").is_ok());
    assert!(matches!(
        load("mailbox.wasm"),
        Err(LoadError::NotASource(_))
    ));
    let mailbox = host().load_mailbox(
        mail_allowed(&server.origin, "read"),
        &read("SUZATARY_FENCE_PLUGINS", "mailbox.wasm"),
    );
    assert!(mailbox.is_ok());
    let as_mailbox = host().load_mailbox(
        mail_allowed(&server.origin, "read"),
        &read("SUZATARY_FENCE_PLUGINS", "fence.wasm"),
    );
    assert!(matches!(as_mailbox, Err(LoadError::NotASource(_))));
}

/// A manifest of the fence plugin that declares one header, and reaches its server only under
/// `/items/` and `/api/`, of which a grant reaches `/api/`.
fn reaching(origin: &str, flow: Flow) -> Allowed {
    let reach = ["/items/".to_owned(), "/api/".to_owned()];
    let paths = ["/api/".to_owned()];
    let api = Places::parse("G", None, Some(origin), &paths).expect("places");
    Allowed::new("fence", &[])
        .and_then(|allowed| allowed.with_reach(origin, Some(&reach)))
        .and_then(|allowed| allowed.with_header("Accept"))
        .and_then(|allowed| {
            allowed.with_grant("PLUGIN_FENCE_API", flow, &["read".to_owned()], &[], api)
        })
        .expect("a manifest of headers and a reach")
}

/// What `fetch` permits, through the host: a header the manifest declares reaches
/// the server and one it does not never does, a path outside the declared prefixes is never sent,
/// and a grant the manifest does not declare, or whose flow gives no bearer, sends nothing.
#[test]
fn a_fetch_with_headers_and_grants_sends_only_what_the_manifest_declares() {
    let server = Server::start();
    let secrets = Arc::new(Secrets {
        values: BTreeMap::new(),
        asked: Mutex::new(Vec::new()),
    });
    let source = host()
        .load(
            reaching(&server.origin, Flow::Password),
            &read("SUZATARY_FENCE_PLUGINS", "fence.wasm"),
            FENCE_SCHEMA,
        )
        .expect("the fence plugin is a source");
    let origin = &server.origin;
    let api = Origin::parse(origin).expect("an origin");
    let cases = [
        (
            format!("header Accept=text/plain {origin}/items/all"),
            Ok(200),
        ),
        (
            format!("header Authorization=Bearer-stolen {origin}/items/all"),
            Err(Refusal::HeaderNotDeclared(Said::clip("Authorization"))),
        ),
        (
            format!("header X-Anything=1 {origin}/items/all"),
            Err(Refusal::HeaderNotDeclared(Said::clip("X-Anything"))),
        ),
        (
            format!("get {origin}/other"),
            Err(Refusal::PathNotAllowed(api.clone())),
        ),
        (
            format!("get {origin}/items/../other"),
            Err(Refusal::PathNotAllowed(api.clone())),
        ),
        (
            format!("granted PLUGIN_FENCE_OTHER {origin}/api/x"),
            Err(Refusal::GrantNotDeclared(Said::clip("PLUGIN_FENCE_OTHER"))),
        ),
        (
            format!("granted PLUGIN_FENCE_API {origin}/api/x"),
            Err(Refusal::GrantNoBearer(named_grant("PLUGIN_FENCE_API"))),
        ),
        (
            format!("granted PLUGIN_FENCE_API {origin}/items/all"),
            Err(Refusal::GrantNotReaching(named_grant("PLUGIN_FENCE_API"))),
        ),
    ];
    for (cursor, outcome) in cases {
        let run = source.sync(&effects(&secrets), Some(cursor.as_bytes()));
        assert_eq!(
            run.fetches
                .iter()
                .map(|fetch| fetch.outcome.clone())
                .collect::<Vec<_>>(),
            std::slice::from_ref(&outcome),
            "{cursor}"
        );
        let sent = server.heads();
        match outcome {
            Ok(_) => {
                assert_eq!(sent.len(), 1, "{cursor}");
                assert!(sent[0].contains("accept: text/plain"), "{cursor}: {sent:?}");
            }
            Err(_) => assert!(sent.is_empty(), "{cursor}: the server heard {sent:?}"),
        }
        assert_eq!(secrets.asked(), Vec::<String>::new(), "{cursor}");
    }
}

fn named_grant(name: &str) -> CredentialName {
    reaching("http://127.0.0.1:1", Flow::Password)
        .granted(name)
        .expect("declared")
        .name()
        .clone()
}

/// A device-code grant signs in at the token endpoint its manifest declares, which is this
/// server: with no stored value it asks the server nothing, and with a refresh token the bearer
/// it mints goes to the grant's origin in the one request that follows.
#[test]
fn a_device_code_grant_sends_its_minted_bearer_to_its_origin_only() {
    let server = Server::start();
    let origin = &server.origin;
    let flow = suzatary_grant::DeviceCode::declare(
        "PLUGIN_FENCE_API",
        (&format!("{origin}/devicecode"), &format!("{origin}/token")),
        "client-1",
        "scope",
    )
    .expect("a flow");
    let source = host()
        .load(
            reaching(origin, Flow::DeviceCode(flow)),
            &read("SUZATARY_FENCE_PLUGINS", "fence.wasm"),
            FENCE_SCHEMA,
        )
        .expect("the fence plugin is a source");
    let cursor = format!("granted PLUGIN_FENCE_API {origin}/api/x");
    let outcomes = |secrets: &Arc<Secrets>| {
        source
            .sync(&effects(secrets), Some(cursor.as_bytes()))
            .fetches
            .iter()
            .map(|fetch| fetch.outcome.clone())
            .collect::<Vec<_>>()
    };

    let unset = Arc::new(Secrets {
        values: BTreeMap::new(),
        asked: Mutex::new(Vec::new()),
    });
    assert_eq!(
        outcomes(&unset),
        [Err(Refusal::CredentialUnset(named_grant(
            "PLUGIN_FENCE_API"
        )))]
    );
    assert!(server.seen().is_empty());

    let held = Arc::new(Secrets {
        values: BTreeMap::from([("PLUGIN_FENCE_API".to_owned(), "0.AAA-refresh".to_owned())]),
        asked: Mutex::new(Vec::new()),
    });
    assert_eq!(outcomes(&held), [Ok(200)]);
    assert_eq!(server.seen(), ["/token", "/api/x"]);
    let heads = server.heads();
    assert!(!heads[0].contains("authorization"), "{heads:?}");
    assert!(
        heads[1].contains("authorization: bearer minted-bearer"),
        "{heads:?}"
    );
}

/// A `sink` is loaded as one and only at 0.7, renders from its object alone, and the host checks
/// every request it renders against the manifest: a path outside the prefixes, or a grant that
/// only reads, refuses the object. A source or a mailbox cannot say it reaches others.
#[test]
fn a_sink_renders_requests_that_the_manifest_then_admits_or_refuses() {
    let server = Server::start();
    let secrets = Arc::new(Secrets {
        values: BTreeMap::new(),
        asked: Mutex::new(Vec::new()),
    });
    let origin = &server.origin;
    let allowed = reaching(origin, Flow::Password)
        .with_header("Title")
        .expect("a header");
    let hosted = host()
        .load_hosted(
            allowed.clone(),
            Files::Table {
                component: &read("SUZATARY_FENCE_PLUGINS", "sink.wasm"),
                schema: "",
            },
        )
        .expect("a sink loads");
    let Hosted::Sink(sink) = hosted else {
        panic!("a sink exports render")
    };
    let prepare =
        |lines: &str| sink.prepare(&effects(&secrets), &Object::new(lines.as_bytes().to_vec()));
    let held = prepare(&format!(
        "post {origin}/items/a - hello\nput {origin}/api/b - there"
    ));
    assert!(held.is_ok(), "both requests are the manifest's: {held:?}");
    let refused = prepare(&format!(
        "post {origin}/items/a - hello\npost {origin}/elsewhere - x"
    ));
    assert!(
        matches!(
            &refused,
            Err(Unperformed::Refused {
                place: 2,
                refusal: Refusal::PathNotAllowed(_)
            })
        ),
        "{refused:?}"
    );
    let reading = prepare(&format!("post {origin}/api/c PLUGIN_FENCE_API x"));
    assert!(
        matches!(
            &reading,
            Err(Unperformed::Refused {
                place: 1,
                refusal: Refusal::GrantNotForSending(_)
            })
        ),
        "{reading:?}"
    );
    let as_source = host().load(
        allowed.clone(),
        &read("SUZATARY_FENCE_PLUGINS", "sink.wasm"),
        "",
    );
    assert!(matches!(as_source, Err(LoadError::NotASource(_))));
    let others = allowed.reaching(Reaches::Others);
    let sink_of_others = host().load_hosted(
        others.clone(),
        Files::Table {
            component: &read("SUZATARY_FENCE_PLUGINS", "sink.wasm"),
            schema: "",
        },
    );
    assert!(sink_of_others.is_ok(), "a sink may reach others");
    let source = host().load(
        others.clone(),
        &read("SUZATARY_FENCE_PLUGINS", "fence.wasm"),
        FENCE_SCHEMA,
    );
    assert!(matches!(
        source,
        Err(LoadError::Reaches { world: "source" })
    ));
    let mailbox = host().load_mailbox(others, &read("SUZATARY_FENCE_PLUGINS", "mailbox.wasm"));
    assert!(matches!(
        mailbox,
        Err(LoadError::Reaches { world: "mailbox" })
    ));
}

/// What the laws make of the fence's lookup over `tape`.
fn looked_over(tape: &Tape) -> Result<suzatary_plugin::Held, Unheld> {
    let manifest = manifest("lookup", "https://search.example.test", &[]);
    let hosted = host()
        .load_hosted(
            manifest,
            Files::Lookup {
                component: &read("SUZATARY_FENCE_PLUGINS", "lookup.wasm"),
            },
        )
        .expect("the fence is a lookup");
    assert!(matches!(hosted, Hosted::Lookup(_)), "it exports ask");
    hold(&hosted, tape)
}

/// A tape for the fence's lookup: one fetch answers two hit lines, and the tape expects them.
fn lookup_tape(expected: &str) -> Tape {
    Tape::parse(
        &PluginName::parse("lookup").expect("a plugin name"),
        &format!(
            "at = \"2026-10-05T10:00:00Z\"\norigins = [\"https://search.example.test\"]\n\
             [lookup]\nquery = \"https://search.example.test/find?q=ada\"\nfetches = 1\n\
             {expected}\n\
             [[answers]]\nurl = \"https://search.example.test/find?q=ada\"\nstatus = 200\n\
             body = '''\nAda\thttps://example.test/ada\tA first note\n\
             Babbage\thttps://example.test/babbage\tA second note\n'''\n"
        ),
    )
    .expect("a tape")
}

/// A lookup is held to its tape: the tape's answer replays and its hits are the guest's, and a tape
/// that expects other hits breaks the `items` law.
#[test]
fn a_lookup_is_held_to_the_hits_its_tape_expects() {
    let hits = "[[lookup.items]]\ntitle = \"Ada\"\nurl = \"https://example.test/ada\"\n\
                snippet = \"A first note\"\n\
                [[lookup.items]]\ntitle = \"Babbage\"\nurl = \"https://example.test/babbage\"\n\
                snippet = \"A second note\"\n";
    let held = looked_over(&lookup_tape(hits)).expect("the tape holds");
    assert_eq!(held.items(), 2);
    let wrong = hits.replace("A second note", "Another note");
    let law = match looked_over(&lookup_tape(&wrong)) {
        Err(Unheld::Broken(broken)) => broken.law,
        other => panic!("{other:?}"),
    };
    assert_eq!(law, Law::Items);
}

/// A patch only adds, so a component built at 0.8.0 loads on the 0.8.1 host. The fixture's names
/// are the same length at both versions, so setting them back to 0.8.0 is what a build against
/// the 0.8.0 package would have made.
#[test]
fn a_component_built_at_an_earlier_patch_still_loads() {
    let fixture = Fixture::new();
    let at_new = read("SUZATARY_FENCE_PLUGINS", "fence.wasm");
    let (from, to) = (b"suzatary:plugin/", b"@0.8.1");
    let mut older = at_new.clone();
    let mut set_back = 0;
    for start in 0..older.len().saturating_sub(64) {
        if older[start..].starts_with(from) {
            let name_end = start
                + older[start..]
                    .iter()
                    .position(|b| *b == b'@')
                    .expect("a version");
            if older[name_end..].starts_with(to) {
                older[name_end + 5] = b'0';
                set_back += 1;
            }
        }
    }
    assert!(set_back > 0, "the fixture names no version of the contract");
    let origin = &fixture.server.origin;
    let source = host()
        .load(manifest("fence", origin, &FENCE), &older, FENCE_SCHEMA)
        .expect("a 0.8.0 component loads");
    let run = source.sync(
        &effects(&fixture.secrets),
        Some(format!("get {origin}/items").as_bytes()),
    );
    assert_eq!(run.result.map(|synced| synced.items.len()), Ok(3));
}
