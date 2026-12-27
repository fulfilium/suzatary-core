//! `suzatary plugin sync` over a loopback feed, run with `SUZATARY_FENCE_PLUGINS` naming `nix build
//! .#suzatary-plugin-fence`'s output, whose `emit` mode stands in for a calendar connector; the
//! production transport refuses loopback, so the test lends the verb a transport that reaches the
//! server it starts.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::thread;

use prodrome_data::schema::Schema as _;
use prodrome_declared::{Declaration, Declared};
use suzatary_base::capability::Secret;
use suzatary_cli::commands::plugin;
use suzatary_google::calendar::{Calendar, Status};
use suzatary_health::health::Reading;
use suzatary_health::health::Register as _;
use suzatary_health::health::plugin::PluginName;
use suzatary_io_access::http::Ureq;
use suzatary_io_access::secrets::Resolves;
use suzatary_io_chains::plugin_store::PluginStore;
use suzatary_plugin::{Budget, Effects, Host, Hosted, Keeps, Rotated, Wall};
use suzatary_services::plugin::Plugins;
use suzatary_services::plugin::{Manifest, Pin, Roots, Whence};
use suzatary_store::store::{Reads, frontier};

struct Feed {
    origin: String,
    body: Arc<Mutex<String>>,
}

impl Feed {
    fn serve(body: &str) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
        let origin = format!(
            "http://127.0.0.1:{}",
            listener.local_addr().expect("an address").port()
        );
        let body = Arc::new(Mutex::new(body.to_owned()));
        let served = Arc::clone(&body);
        thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let mut reader = BufReader::new(&stream);
                let mut line = String::new();
                while reader.read_line(&mut line).is_ok_and(|read| read > 0) && line.trim() != "" {
                    line.clear();
                }
                let body = served
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .clone();
                let _ = write!(
                    &stream,
                    "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            }
        });
        Self { origin, body }
    }

    fn set(&self, body: &str) {
        body.clone_into(&mut self.body.lock().unwrap_or_else(PoisonError::into_inner));
    }
}

struct Links(BTreeMap<String, String>);

impl Resolves for Links {
    fn get(
        &self,
        name: &str,
        _reason: &str,
    ) -> Result<Option<Secret>, suzatary_io_access::secrets::SecretError> {
        Ok(self.0.get(name).map(Secret::new))
    }
}

impl Keeps for Links {
    fn keep(&self, _: Rotated) -> Result<(), suzatary_io_access::secrets::SecretError> {
        panic!("a calendar link never rotates")
    }
}

/// The addresses the review's attendees are given by: as a name, inside a quoted display name,
/// in mixed case, and as a `mailto:` alone.
const ADDRESSES: [&str; 4] = [
    concat!("mira", "@", "example.invalid"),
    concat!("bo", "@", "example.invalid"),
    concat!("Cy", "@", "Example.Invalid"),
    concat!("dee", "@", "example.invalid"),
];

fn no_address_is_kept(dir: &Path, attendees: &suzatary_google::calendar::Attendees) {
    assert_eq!((attendees.named().len(), attendees.unnamed()), (1, 4));
    for address in ADDRESSES {
        assert_eq!(
            suzatary_testkit::files_holding(dir, address),
            Vec::<PathBuf>::new()
        );
    }
}

/// One occurrence today as a calendar source emits it, at the reading schema: `attendees` as the
/// feed named them, addresses among them, which the host's door must count and never keep.
fn occurrence(uid: &str, title: &str, status: &str, attendees: &[&str], unnamed: i64) -> String {
    use prodrome_data::literal::Value;
    use suzatary_google::calendar::{CalendarName, OccurrenceId, When};
    let schema = Declaration::admit(suzatary_google::calendar::SCHEMA).expect("lawful");
    let today = chrono::Utc::now().date_naive();
    let key = OccurrenceId::new(
        CalendarName::parse("PLUGIN_ICS_HOME").expect("a calendar"),
        uid,
        &format!("{}T150000Z", today.format("%Y%m%d")),
    )
    .expect("an id")
    .key();
    let day = today.format("%Y-%m-%d");
    let when = When::parse(&format!("{day}T15:00:00Z/{day}T16:00:00Z")).expect("a span");
    let at = prodrome_data::literal::Datetime::new(2026, 10, 5, 10, 0, 0, 0).expect("an instant");
    let fields = [
        ("occurrence", Value::str(key)),
        ("at", Value::Datetime(at)),
        ("actor", Value::str("ics")),
        ("title", Value::str(title)),
        ("when", Value::str(when.print())),
        ("place", Value::str("")),
        (
            "attendees",
            Value::Tuple(attendees.iter().map(|name| Value::str(*name)).collect()),
        ),
        ("unnamed", Value::int(unnamed)),
        ("status", Value::str(status)),
        ("name", Value::str("")),
    ];
    let call = Value::call(
        "Learned",
        fields
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect(),
    );
    prodrome_data::event::canonical(&Declared::from_value(&schema, call).expect("an event"))
}

fn calendar(review: &str) -> String {
    let [mira, bo, cy, _] = ADDRESSES;
    let bo = format!("Bo Example <{bo}>");
    format!(
        "{}\n{}\n",
        occurrence("daily", "Daily", "confirmed", &[], 0),
        occurrence("review", "Review", review, &["Ada", mira, &bo, cy], 1),
    )
}

fn components() -> PathBuf {
    std::env::var_os("SUZATARY_FENCE_PLUGINS").map_or_else(
        || {
            panic!(
                "SUZATARY_FENCE_PLUGINS is not set: it names `nix build .#suzatary-plugin-fence`'s \
                 output"
            )
        },
        PathBuf::from,
    )
}

fn manifest(origin: &str) -> Manifest {
    #[derive(serde::Deserialize)]
    struct Instance {
        #[serde(deserialize_with = "suzatary_services::plugin::manifests")]
        plugins: Vec<Manifest>,
    }
    let Pin {
        from,
        component,
        schema,
    } = (plugin::bundled::Files::read(&components().join("calendar")))
        .unwrap_or_else(|failed| panic!("the fence's calendar bundle: {failed}"))
        .pin(Whence::Release(PluginName::known("calendar")));
    toml::from_str::<Instance>(&format!(
        r#"
        [[plugins]]
        name = "ics"
        from = "{from}"
        component = "{component}"
        schema = "{schema}"
        origins = ["{origin}"]
        credentials = ["PLUGIN_ICS_HOME", "PLUGIN_ICS_WORK"]
        "#,
    ))
    .expect("the calendar's manifest")
    .plugins
    .remove(0)
}

/// Where the test's bundles are read: the fence output is the release.
fn roots() -> Roots {
    Roots {
        release: components(),
        fetched: components(),
        data: components(),
    }
}

fn files(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .map(|entries| {
            entries
                .map(|entry| {
                    entry
                        .expect("an entry")
                        .file_name()
                        .to_string_lossy()
                        .into_owned()
                })
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

/// When `plugin`'s `link` last synced, as the sources' health holds it.
fn synced(
    healths: &suzatary_health::health::Healths<suzatary_health::health::SourceKey>,
    plugin: &suzatary_health::health::plugin::PluginName,
    link: &str,
) -> Option<suzatary_health::health::Instant> {
    let credential =
        suzatary_health::health::plugin::CredentialName::parse(plugin, link).expect("a credential");
    healths
        .health(&suzatary_health::health::SourceKey::Link {
            plugin: plugin.clone(),
            credential,
        })
        .and_then(suzatary_health::health::Health::succeeded)
}

/// What the first sync says of its two links, and never the link itself.
fn the_first_line_is_said_without_the_link(first: &plugin::Report) {
    assert!(first.line.starts_with("plugin ics: "), "{}", first.line);
    assert!(first.line.contains("PLUGIN_ICS_HOME 200"), "{}", first.line);
    assert!(
        first
            .line
            .contains("PLUGIN_ICS_WORK refused (PLUGIN_ICS_WORK is declared and not set)"),
        "{}",
        first.line
    );
    assert!(!first.line.contains("s3cret"), "the link is never said");
}

/// The files a plugin's store and its directory hold after a sync.
fn the_store_holds_its_files(ics: &Path) {
    assert_eq!(
        files(&ics.join("store")),
        [
            ".gitattributes",
            ".gitignore",
            ".heads",
            ".lock",
            ".writes",
            "objects",
            "schema",
            "store.lock"
        ]
    );
    assert_eq!(files(ics), [".store.lock", "cursor", "store"]);
}

#[test]
fn a_sync_learns_once_keeps_its_health_and_reads_a_cancellation() {
    let feed = Feed::serve(&calendar("confirmed"));
    let scratch = suzatary_testkit::scratch("plugin");
    let manifest = manifest(&feed.origin);
    let plugins = Plugins {
        manifests: vec![manifest.clone()],
        cache: scratch.path().join("cache"),
    };
    let effects = Effects {
        http: Arc::new(Ureq::new()),
        secrets: Arc::new(Links(BTreeMap::from([(
            "PLUGIN_ICS_HOME".to_owned(),
            format!("{}/calendar/private-s3cret/basic.ics", feed.origin),
        )]))),
        wall: Wall::System,
    };
    let host = Host::new(Budget::default()).expect("the host");
    let health = suzatary_io_local::source_health::beside(&scratch.path().join("triage-heartbeat"));
    let loaded = || {
        let files = plugin::bundled::Files::pinned(&manifest, &roots()).expect("the bundle");
        match host.load_hosted(manifest.allowed().clone(), &files.component, &files.schema) {
            Ok(Hosted::Source(source)) => Ok(source),
            Ok(_) => Err("the calendar bundle is a source".to_owned()),
            Err(refused) => Err(refused.to_string()),
        }
    };
    let sync = || plugin::sync(loaded(), &manifest, &plugins, &effects, &health);
    let learnt = |report: &plugin::Report| report.learnt.expect("stored");
    let first = sync();
    assert_eq!(learnt(&first).written, 2, "{}", first.line);
    the_first_line_is_said_without_the_link(&first);
    let ics = plugins.cache.join("plugins/ics");
    the_store_holds_its_files(&ics);
    let healths = health.healths().expect("the health reads");
    assert!(synced(&healths, manifest.name(), "PLUGIN_ICS_HOME").is_some());
    assert_eq!(synced(&healths, manifest.name(), "PLUGIN_ICS_WORK"), None);
    let kept = std::fs::read_to_string(scratch.path().join(suzatary_io_local::source_health::FILE))
        .expect("the health");
    assert!(!kept.contains("s3cret"), "the link is never kept");

    let again = sync();
    assert_eq!(
        (learnt(&again).written, learnt(&again).known),
        (0, 2),
        "what the store holds is known and written once: {}",
        again.line
    );

    feed.set(&calendar("cancelled"));
    let cancelled = sync();
    assert_eq!(learnt(&cancelled).written, 1, "{}", cancelled.line);
    let store = PluginStore::at(plugins.store(manifest.name()))
        .read()
        .expect("reads")
        .expect("a store");
    let read = Calendar::of(&frontier(&store.nodes().expect("reads")));
    let today = chrono::Utc::now().date_naive();
    let days = read.days(today, 1, &|utc| utc);
    let review = days[0]
        .entries
        .iter()
        .find(|entry| entry.content.title() == "Review")
        .expect("today's review");
    assert_eq!(review.content.status(), Status::Cancelled);
    no_address_is_kept(&ics, review.content.attendees());

    // A cursor that is there and cannot be read fails the run rather than reading as none and
    // reporting the whole window again.
    let cursor = plugins.cache.join("plugins/ics/cursor");
    std::fs::remove_file(&cursor).expect("removed");
    std::fs::create_dir(&cursor).expect("a directory where the cursor belongs");
    let unread = sync();
    assert!(unread.learnt.is_none(), "{}", unread.line);
    assert!(
        unread.line.contains("its cursor could not be read"),
        "{}",
        unread.line
    );
    let ran = health.healths().expect("the health reads");
    let plugin = suzatary_health::health::SourceKey::Plugin(manifest.name().clone());
    assert!(
        matches!(ran.reading(&plugin), Some(Reading::Failing { words, .. })
            if words.contains("its cursor could not be read")),
        "{ran:?}"
    );
}

/// A tape for the fence's mailbox, which opens the grant `PLUGIN_MAILBOX_PASSWORD` and fetches the
/// INBOX: two messages on a scripted server, then a script of two runs from the cursor.
const MAILBOX_TAPE: &str = r#"
at = "2026-11-30T09:00:00Z"
servers = ["imap.example.test:993"]
credentials = { PLUGIN_MAILBOX_PASSWORD = "not-a-password" }

[[grants]]
name = "PLUGIN_MAILBOX_PASSWORD"
flow = "password"
purpose = ["read"]
server = "imap.example.test:993"

[mailbox]
user = "ada@example.test"
ask = { routine = "2026-11-23" }

[[mailbox.folders]]
name = "INBOX"
role = "inbox"
messages = [
  "From: Ada <ada@example.test>\r\nSubject: one\r\n\r\nhello\r\n",
  "From: Ada <ada@example.test>\r\nSubject: two\r\n\r\nhello\r\n",
]

[[steps]]
items = 2

[[steps]]
ask = { older = [{ from = "ada" }] }
items = 2
"#;

/// The bundle `kind` names (`mailbox` or `sink`) in `scratch`/`name`, over the fence's component of
/// that kind, with `tape` as its one tape.
fn bundle(kind: &str, scratch: &Path, name: &str, tape: &str) -> PathBuf {
    let dir = scratch.join(name);
    std::fs::create_dir_all(dir.join("tapes")).expect("a bundle directory");
    std::fs::copy(
        components().join(format!("{kind}.wasm")),
        dir.join(format!("{kind}.wasm")),
    )
    .expect("a component");
    std::fs::write(dir.join(format!("{kind}.schema")), "it reads no schema\n").expect("a schema");
    std::fs::write(
        dir.join("plugin.toml"),
        format!("name = \"{kind}\"\ncomponent = \"{kind}.wasm\"\nschema = \"{kind}.schema\"\n"),
    )
    .expect("a manifest");
    std::fs::write(dir.join("tapes/two.tape"), tape).expect("a tape");
    dir
}

/// `plugin check` reads the world from the component, and holds a mailbox's tape to the laws over
/// its scripted server, then to the runs the tape scripts.
#[test]
fn a_mailbox_bundles_tape_is_held_to_the_laws_by_plugin_check() {
    let scratch = suzatary_testkit::scratch("mailbox-check");
    let check = |name: &str, tape: &str| {
        let dir = bundle("mailbox", scratch.path(), name, tape);
        let files = plugin::bundled::Files::read(&dir).expect("the bundle");
        plugin::check::admitted(&dir, &files).map(|admitted| admitted.tapes)
    };
    let held = check("held", MAILBOX_TAPE).expect("the tape holds");
    assert_eq!(
        held,
        ["  tape tapes/two.tape: replays, items, deterministic, idempotent, steps (2 items)"]
    );
    let broken = check(
        "broken",
        &MAILBOX_TAPE.replace("items = 2\n\n[[steps]]", "items = 3\n\n[[steps]]"),
    )
    .expect_err("a step that counts wrong");
    assert!(
        format!("{broken:#}").contains("the law `steps`: step 1: it answered 2, not 3"),
        "{broken:#}"
    );
}

/// A tape for the fence's sink: two requests of one object, the first signed by a grant that sends.
const SINK_TAPE: &str = r#"
at = "2026-11-30T09:00:00Z"
origins = ["https://login.example.test"]
headers = ["Title"]
reaches = "others"
credentials = { PLUGIN_SINK_PUSH = "refresh-token" }

[[reach]]
origin = "https://push.example.test"
paths = ["/v1/"]

[[grants]]
name = "PLUGIN_SINK_PUSH"
flow = { kind = "device-code", token = "https://login.example.test/token", device = "https://login.example.test/devicecode", client-id = "client", scope = "push" }
purpose = ["send"]
origin = "https://push.example.test"
paths = ["/v1/"]

[[answers]]
url = "https://login.example.test/token"
status = 200
body = '{"access_token":"bearer"}'

[[answers]]
url = "https://push.example.test/v1/send"
status = 200
body = ""

[[answers]]
url = "https://push.example.test/v1/note"
status = 200
body = ""

[sink]
object = "post https://push.example.test/v1/send PLUGIN_SINK_PUSH two things wait\nput https://push.example.test/v1/note - one thing"

[[sink.sends]]
method = "post"
url = "https://push.example.test/v1/send"
headers = { Title = "Suzatary" }
body = "two things wait"
grant = "PLUGIN_SINK_PUSH"

[[sink.sends]]
method = "put"
url = "https://push.example.test/v1/note"
headers = { Title = "Suzatary" }
body = "one thing"
"#;

/// `plugin check` hosts a sink over a tape: it renders the object, checks each request against
/// the manifest, performs them against the tape's answers (the grant's token endpoint included),
/// and names the refusal a tape expects.
#[test]
fn a_sink_bundles_tape_is_held_to_the_laws_by_plugin_check() {
    let scratch = suzatary_testkit::scratch("sink-check");
    let check = |name: &str, tape: &str| {
        let dir = bundle("sink", scratch.path(), name, tape);
        let files = plugin::bundled::Files::read(&dir).expect("the bundle");
        plugin::check::admitted(&dir, &files).map(|admitted| admitted.tapes)
    };
    assert_eq!(
        check("held", SINK_TAPE).expect("the tape holds"),
        ["  tape tapes/two.tape: replays, items, deterministic (2 requests, reaches others)"]
    );
    let (opening, _) = SINK_TAPE.split_once("[sink]").expect("a sink table");
    let refusal = format!(
        "{opening}[sink]\nobject = \"post https://push.example.test/other - x\"\n\
         refuses = \"reached only under declared paths\"\n"
    );
    assert_eq!(
        check("refused", &refusal).expect("the refusal holds"),
        ["  tape tapes/two.tape: replays, deterministic (0 items, reaches others)"]
    );
    for (from, to, said) in [
        (
            "body = \"one thing\"",
            "body = \"another thing\"",
            "the law `items`: request 2: its body is",
        ),
        (
            "v1/send PLUGIN_SINK_PUSH two",
            "v1/send - two",
            "the law `items`: request 1: its grant is None",
        ),
        (
            "https://login.example.test/token\"\nstatus",
            "https://login.example.test/nowhere\"\nstatus",
            "the law `replays`: a request was refused",
        ),
    ] {
        let name = format!("broken-{said}").replace(|c: char| !c.is_ascii_alphanumeric(), "-");
        let broken = check(&name, &SINK_TAPE.replace(from, to)).expect_err(to);
        assert!(format!("{broken:#}").contains(said), "{broken:#}");
    }
}

/// A tape for the fence's mailbox over a device-code grant whose token endpoint answers `token`
/// with status 200 unless it says another, followed by `rest`: more top-level words go before
/// the tape's own, and steps after it.
fn grant_tape(opening: &str, token: &str, rest: &str) -> String {
    format!(
        r#"{opening}
at = "2026-11-30T09:00:00Z"
servers = ["imap.example.test:993"]
origins = ["https://login.example.test"]
credentials = {{ PLUGIN_MAILBOX_LOGIN = "refresh-token" }}

[[grants]]
name = "PLUGIN_MAILBOX_LOGIN"
flow = {{ kind = "device-code", token = "https://login.example.test/token", device = "https://login.example.test/devicecode", client-id = "client", scope = "imap" }}
purpose = ["read"]
server = "imap.example.test:993"

[mailbox]
user = "ada@example.test"
ask = {{ routine = "2026-11-23" }}

[[mailbox.folders]]
name = "INBOX"
role = "inbox"
messages = ["From: Ada <ada@example.test>\r\nSubject: one\r\n\r\nhello\r\n"]

[[answers]]
url = "https://login.example.test/token"
{token}
{rest}"#
    )
}

const SIGNS_IN: &str = "status = 200\nbody = '{\"access_token\":\"bearer\"}'";
const LAPSED: &str = "status = 400\nbody = '{\"error\":\"invalid_grant\"}'";

/// The host refuses a grant when its sign-in fails, and a tape says so with the token endpoint's
/// answer: a first run that fails, held to the host's words and the same twice, or a grant that
/// lapses between two runs.
#[test]
fn a_grant_the_host_refuses_is_a_run_that_fails_as_the_tape_says() {
    let scratch = suzatary_testkit::scratch("mailbox-lapsed");
    let check = |name: &str, tape: &str| {
        let dir = bundle("mailbox", scratch.path(), name, tape);
        let files = plugin::bundled::Files::read(&dir).expect("the bundle");
        plugin::check::admitted(&dir, &files).map(|admitted| admitted.tapes)
    };
    let opening = "fails = \"its sign-in has ended\"\n";
    let lapsed = check("lapsed", &grant_tape(opening, LAPSED, "")).expect("the tape holds");
    assert_eq!(
        lapsed,
        ["  tape tapes/two.tape: replays, deterministic (0 items)"]
    );
    let lapses_later = format!(
        "[[steps]]\nitems = 1\n\n[[steps]]\nfails = \"its sign-in has ended\"\n\n[[steps.answers]]\n\
         url = \"https://login.example.test/token\"\n{LAPSED}\n"
    );
    let later = check("later", &grant_tape("", SIGNS_IN, &lapses_later)).expect("the tape holds");
    assert_eq!(
        later,
        ["  tape tapes/two.tape: replays, items, deterministic, idempotent, steps (1 items)"]
    );
    let broken = check("signs-in", &grant_tape(opening, SIGNS_IN, "")).expect_err("it answers");
    assert!(
        format!("{broken:#}").contains("the law `replays`: it answered, and should fail"),
        "{broken:#}"
    );
}

/// The messages `MAILBOX_TAPE`'s INBOX holds, answered over its scripted server by the fence's
/// mailbox, then held beside the INBOX leaf of a maildir that holds `kept` of them.
fn compared(scratch: &Path, name: &str, kept: &[&str]) -> suzatary_io_mail::compare::Comparison {
    let dir = bundle("mailbox", scratch, name, MAILBOX_TAPE);
    let files = plugin::bundled::Files::read(&dir).expect("the bundle");
    let tape = suzatary_plugin::Tape::parse(&PluginName::known("mailbox"), MAILBOX_TAPE)
        .expect("the tape");
    let source = Host::new(Budget::default())
        .expect("a host")
        .load_mailbox(tape.allowed().clone(), &files.component)
        .expect("the component");
    let world = tape.world();
    let account = world.mailbox().expect("the tape's mailbox");
    let opens: Arc<dyn suzatary_plugin::imap::Opens> = account.clone();
    let day = chrono::NaiveDate::from_ymd_opt(2026, 11, 23).expect("a day");
    let pulled = source
        .pull(&world.effects(), opens, account.ask(), None)
        .result
        .expect("the run answers");
    let root = scratch.join(format!("{name}-mail"));
    let leaf = root.join("ada-at-example-test/INBOX/cur");
    std::fs::create_dir_all(&leaf).expect("a maildir");
    for (n, text) in kept.iter().enumerate() {
        std::fs::write(leaf.join(format!("{n}:2,S")), text).expect("a message");
    }
    let by = suzatary_mail::mail::account::ByPlugin {
        plugin: "mailbox".to_owned(),
        inbox_folders: suzatary_mail::mail::folders::Folders::new(vec!["INBOX".to_owned()])
            .expect("a folder"),
        kept_folders: Vec::new(),
    };
    let ada = suzatary_mail::mail::account::MailAccount {
        email: suzatary_mail::mail::account_email::AccountEmail::new("ada@example.test")
            .expect("an address"),
        subdir: "ada-at-example-test".to_owned(),
        sync: suzatary_mail::mail::account::Sync::Plugin(by),
    };
    plugin::compare::beside(vec![pulled], &ada, (&root, day)).expect("the comparison")
}

/// `plugin compare` counts, by canonical hash and with no subject or address in what it prints,
/// what a plugin's answer and a maildir share: a maildir that lacks a message is not equal.
#[test]
fn a_maildir_that_lacks_a_message_the_plugin_answers_is_not_equal() {
    const ONE: &str = "From: Ada <ada@example.test>\r\nSubject: one\r\n\r\nhello\r\n";
    const TWO: &str = "From: Ada <ada@example.test>\r\nSubject: two\r\n\r\nhello\r\n";
    let scratch = suzatary_testkit::scratch("mailbox-compare");
    let same = compared(scratch.path(), "same", &[ONE, TWO]);
    assert!(same.equal(), "{same}");
    assert_eq!(
        same.to_string(),
        "INBOX: 2 in both, 0 only in the plugin's answer, 0 only in the maildir\n"
    );
    let short = compared(scratch.path(), "short", &[ONE]);
    assert!(!short.equal(), "{short}");
    assert_eq!(
        short.to_string(),
        "INBOX: 1 in both, 1 only in the plugin's answer, 0 only in the maildir\n"
    );
}

/// A sink's table may name, with no flow, the grant of the instance the tape stands for: the tape
/// signs it in, and the laws still hold its requests to the grant's origin, paths and purpose.
#[test]
fn a_sink_tape_holds_a_flowless_grant_to_its_paths() {
    let scratch = suzatary_testkit::scratch("sink-flowless");
    let flowless = SINK_TAPE
        .replace("PLUGIN_SINK_PUSH", "PLUGIN_ACCOUNT_PUSH")
        .lines()
        .filter(|line| !line.starts_with("flow = "))
        .collect::<Vec<_>>()
        .join("\n");
    let check = |name: &str, tape: &str| {
        let dir = bundle("sink", scratch.path(), name, tape);
        let files = plugin::bundled::Files::read(&dir).expect("the bundle");
        plugin::check::admitted(&dir, &files).map(|admitted| admitted.tapes)
    };
    assert_eq!(
        check("admitted", &flowless).expect("the tape holds"),
        ["  tape tapes/two.tape: replays, items, deterministic (2 requests, reaches others)"]
    );
    let outside = flowless.replace("/v1/send", "/v2/send");
    let refused = check("outside", &outside).expect_err("a path outside the grant's");
    assert!(
        format!("{refused:#}").contains(
            "request 1 is refused: https://push.example.test is reached only under declared paths"
        ),
        "{refused:#}"
    );
}

/// A mail account of a plugin whose one grant is `flow`'s.
fn signed_in_bundle(name: &str, flow: &str) -> String {
    let upper = name.to_uppercase();
    // A device-code grant is named by its slot.
    let slot = if flow.contains("auth-code") {
        "LOGIN"
    } else {
        "IMAP"
    };
    let (parts, client) = if flow.contains("auth-code") {
        (
            "parts = [\"mail\"], ",
            format!(
                r#"  {{ oauth-client = "PLUGIN_{upper}_{slot}", label = "client", text = "Make one." }},"#
            ),
        )
    } else {
        ("", String::new())
    };
    format!(
        r#"
name = "{name}"
component = "{name}.wasm"
schema = "{name}.schema"

[setup]
group = "mail"
title = "a mail account"
origins = ["https://login.example.test"]
servers = ["imap.example.test:993"]
params = [{{ name = "address", kind = "address" }}]
steps = [
  {{ consent = "PLUGIN_{upper}_{slot}", label = "read", text = "Sign in.", purpose = ["read"], {parts}server = "imap.example.test:993", flow = {flow} }},
{client}
]
"#
    )
}

const CODE_FLOW: &str = r#"{ kind = "auth-code", authorize = "https://login.example.test/authorize", token = "https://login.example.test/token", client-id = "PLUGIN_CODE_CLIENT_ID", client-secret = "PLUGIN_CODE_CLIENT_SECRET", parts = [{ name = "mail", sentence = "its mail", scopes = ["imap"] }] }"#;

const DEVICE_FLOW: &str = r#"{ kind = "device-code", client-id = "client", scope = "imap", token = "https://login.example.test/token", device = "https://login.example.test/devicecode" }"#;

/// The secret store behind one grant: its kept sign-in, and the same word for any client it names.
struct Signed {
    grant: String,
    kept: &'static str,
}

impl Resolves for Signed {
    fn get(
        &self,
        name: &str,
        _reason: &str,
    ) -> Result<Option<Secret>, suzatary_io_access::secrets::SecretError> {
        Ok(Some(Secret::new(if name == self.grant {
            self.kept
        } else {
            "client"
        })))
    }
}

impl Keeps for Signed {
    fn keep(&self, _: Rotated) -> Result<(), suzatary_io_access::secrets::SecretError> {
        panic!("this provider rotates nothing")
    }
}

/// The fence's mailbox behind every table, over one scripted server.
struct Fenced {
    allowed: suzatary_services::plugin::Allowed,
    effects: Effects,
}

impl suzatary_io_mail::plugged::Mailboxes for Fenced {
    fn load(&self, _: &str) -> Result<(suzatary_plugin::MailSource, Effects), String> {
        let component = plugin::bundled::Files::read(&fence_mailbox())?.component;
        let source = Host::new(Budget::default())
            .map_err(|refused| refused.to_string())?
            .load_mailbox(self.allowed.clone(), &component)
            .map_err(|refused| refused.to_string())?;
        Ok((source, self.effects.clone()))
    }

    fn servers(&self, _: String) -> Box<dyn suzatary_plugin::imap::Opens> {
        Box::new(OneServer)
    }
}

struct OneServer;

impl suzatary_plugin::imap::Opens for OneServer {
    fn open(
        &self,
        grant: &suzatary_services::plugin::Grant,
        credential: &dyn Fn(
            &suzatary_services::plugin::Admitted<suzatary_services::plugin::Reads>,
        ) -> Result<
            suzatary_plugin::Credential,
            suzatary_health::health::plugin::Refusal,
        >,
    ) -> Result<Box<dyn suzatary_plugin::imap::Reading>, suzatary_plugin::imap::SessionError> {
        use suzatary_plugin::imap::scripted::{Log, Mailbox, Scripted};
        use suzatary_plugin::imap::{Endpoint, Reach, Session, Trust};
        let endpoint = Endpoint::new("imap.example.test", 993, Reach::Public, Trust::Roots)?;
        let inbox = Mailbox::numbered("INBOX", Vec::<Vec<u8>>::new());
        let connected = Scripted::new(Log::default(), vec![inbox]).connected(&endpoint, grant)?;
        let session = Session::sign_in(connected, "ada@example.test", |admitted| {
            credential(admitted)
        })?;
        Ok(Box::new(session))
    }
}

fn fence_mailbox() -> PathBuf {
    let scratch = suzatary_testkit::this_test().join("fence-mailbox");
    if scratch.join("mailbox/plugin.toml").exists() {
        scratch.join("mailbox")
    } else {
        bundle("mailbox", &scratch, "mailbox", "")
    }
}

/// Every consent and secret held: a lapsed grant is still a stored one.
struct Kept;

impl suzatary_connect::secrets::Secrets for Kept {
    fn secret_state(
        &self,
        _: &suzatary_connect::settings::Settable,
    ) -> suzatary_connect::secrets::SecretState {
        suzatary_connect::secrets::SecretState::Set
    }

    fn mail_grants(
        &self,
        _: &suzatary_mail::mail::account::MailAccount,
    ) -> suzatary_connect::secrets::MailGrants {
        suzatary_connect::secrets::MailGrants {
            slots: [suzatary_mail::mail::slot::Slot::Imap].into(),
            account: suzatary_connect::secrets::CodeGrant {
                held: true,
                client: suzatary_connect::secrets::SecretState::Set,
            },
        }
    }
}

/// The box's open cards, after it noticed `health` at `now`: every rule's, not the failing one's
/// alone.
fn noticed_cards(
    declared: &suzatary_connect::connect::Declared,
    health: &suzatary_health::health::Healths<suzatary_health::health::SourceKey>,
    now: suzatary_health::health::Instant,
    inbox: &suzatary_stores::stores::InMemory<suzatary_inbox::secretary::inbox_event::InboxEvent>,
    conversations: &suzatary_stores::stores::conversations::InMemory,
) -> Vec<suzatary_inbox::secretary::proposal::Proposal> {
    use suzatary_connect::settings::{MODEL_TOKEN, Settables};
    let fold = || suzatary_inbox::secretary::inbox::fold(inbox).expect("a fold");
    suzatary_cards::secretary::noticed::due(
        &suzatary_cards::secretary::noticed::Seen {
            settables: &Settables::derive(MODEL_TOKEN, None, &declared.plugins),
            secrets: &Kept,
            model: "a-cli/a-model",
            answered: &suzatary_health::health::Healths::default(),
            open: &[],
            declared: Some(declared),
            health: Some(health),
            heard: Some(&std::collections::BTreeSet::new()),
            pushed: &suzatary_connect::settings::remote::Pushed::Nowhere,
            now,
        },
        &fold(),
    )
    .file(
        conversations.conversations(),
        inbox,
        prodrome_data::instant::datetime_of(now).expect("in range"),
    )
    .expect("filed");
    fold()
        .objects()
        .filter(|object| {
            object.asked.proposer == suzatary_inbox::secretary::proposer::Proposer::Box
                && object.reading.open()
        })
        .map(|object| object.asked.proposal.clone())
        .collect()
}

/// A grant that lapses during a mail sync is one card to sign in again, still the one card a month
/// later, and no card once a sync signs in: for a code grant and for a device-code grant.
#[test]
fn a_grant_that_lapses_during_a_mail_sync_is_one_card_to_sign_in() {
    use suzatary_connect::connect::{Connection, Declared};
    use suzatary_inbox::secretary::acts::Act;
    use suzatary_inbox::secretary::proposal::Proposal;
    for (name, flow, kept) in [
        ("code", CODE_FLOW, "mail 1//refresh"),
        ("device", DEVICE_FLOW, "1//refresh"),
    ] {
        let release =
            suzatary_services::plugin::Release::default().shipping(&signed_in_bundle(name, flow));
        let mut declared = Declared {
            release,
            ..Declared::default()
        }
        .with(&Connection::parse(name, &["ada@example.test".to_owned()]).expect("an account"))
        .expect("added");
        let mut accounts = Vec::from(declared.accounts.clone());
        match &mut accounts[0].sync {
            suzatary_mail::mail::account::Sync::Plugin(plugged) => {
                plugged.inbox_folders =
                    suzatary_mail::mail::folders::Folders::new(vec!["INBOX".to_owned()])
                        .expect("a folder");
            }
            other @ suzatary_mail::mail::account::Sync::Proton(_) => panic!("{other:?}"),
        }
        declared.accounts =
            suzatary_mail::mail::account::Roster::new(accounts).expect("one account is a roster");
        let allowed = declared.plugins[0].allowed().clone();
        let grant = allowed.grants().next().expect("a grant").name().to_string();
        let answer = |status, body: &str| Ok(suzatary_io_access::http::Resp::new(status, body));
        let fenced = Arc::new(Fenced {
            allowed,
            effects: Effects {
                http: Arc::new(suzatary_io_access::http::Scripted::answering(vec![
                    answer(400, r#"{"error":"invalid_grant"}"#),
                    answer(200, r#"{"access_token":"bearer"}"#),
                ])),
                secrets: Arc::new(Signed { grant, kept }),
                wall: Wall::System,
            },
        });
        let scratch = suzatary_testkit::this_test().join(name);
        std::fs::create_dir_all(scratch.join("imap")).expect("a state directory");
        let syncer = suzatary_io_mail::sync::Syncer::new(
            declared.accounts.clone(),
            scratch.join("Mail"),
            "true",
            scratch.join("mbsyncrc"),
            scratch.join("imap"),
            fenced,
        );
        let inbox = suzatary_stores::stores::InMemory::default();
        let conversations = suzatary_stores::stores::conversations::InMemory::default();
        let start = chrono::Utc::now().naive_utc();
        let mut health = suzatary_health::health::Healths::default();
        let mut sync = |at| {
            health = health.join(&suzatary_health::health::Healths::of_sync(
                &syncer.sync(
                    at,
                    chrono::Utc::now().date_naive(),
                    &std::collections::BTreeMap::new(),
                ),
                at,
            ));
            health.clone()
        };
        let lapsed = sync(start);
        for later in [chrono::Duration::zero(), chrono::Duration::days(30)] {
            let cards = noticed_cards(&declared, &lapsed, start + later, &inbox, &conversations);
            match (name, cards.as_slice()) {
                ("code", [Proposal::Act(Act::AuthCode { .. })])
                | ("device", [Proposal::Act(Act::Consent(_))]) => {}
                other => panic!("{other:?} with {lapsed:?}"),
            }
        }
        let back = start + chrono::Duration::days(31);
        let signed_in = sync(back);
        let cards = noticed_cards(&declared, &signed_in, back, &inbox, &conversations);
        assert!(cards.is_empty(), "{cards:?} with {signed_in:?}");
    }
}
