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
use suzatary_plugin::{Budget, Effects, Host, Keeps, Rotated, Wall};
use suzatary_services::plugin::Plugins;
use suzatary_services::plugin::{Manifest, Roots, Whence};
use suzatary_store::store::Reads;

/// A feed whose body the test changes between syncs.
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

/// The calendar's link, set; nothing else is.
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

/// Ada is named and the four others counted, and no file under `dir` holds an address in any case.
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
    ];
    let call = Value::call(
        "Learned",
        fields
            .into_iter()
            .map(|(name, value)| (name.to_owned(), value))
            .collect(),
    );
    prodrome_data::event::canonical(&Declared::from_value(&schema, &call).expect("an event"))
}

/// A daily meeting and a review today whose status the test changes between syncs.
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

/// The calendar's table, pinned to the fence output's `calendar` bundle by its digests.
fn manifest(origin: &str) -> Manifest {
    let pin = (plugin::bundled::Files::read(&components().join("calendar")))
        .unwrap_or_else(|failed| panic!("the fence's calendar bundle: {failed}"))
        .pin(Whence::Release(PluginName::known("calendar")));
    toml::from_str(&format!(
        r#"
        name = "ics"
        from = "{}"
        component = "{}"
        schema = "{}"
        origins = ["{origin}"]
        credentials = ["PLUGIN_ICS_HOME", "PLUGIN_ICS_WORK"]
        "#,
        pin.from, pin.component, pin.schema
    ))
    .expect("the calendar's manifest")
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
    let sync = || plugin::sync(&host, &manifest, &roots(), &plugins, &effects, &health);

    let learnt = |report: &plugin::Report| report.learnt.expect("stored");
    let first = sync();
    assert_eq!(learnt(&first).written, 2, "{}", first.line);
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
    let ics = plugins.cache.join("plugins/ics");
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
    assert_eq!(files(&ics), [".store.lock", "cursor", "store"]);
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
    let read = Calendar::of(&store.nodes().expect("reads"));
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
