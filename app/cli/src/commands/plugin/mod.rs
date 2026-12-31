//! `suzatary plugin sync`: run each declared plugin and learn what it reports into the cache
//! tier; learning is idempotent, and the cursor is saved after the learning, so a run cut short
//! is run again. `suzatary plugin check` holds a bundle to the host's laws offline.

mod admit;
pub mod bundled;
pub(crate) mod calendar_copies;
mod calendar_read_back;
pub(crate) mod calendar_sink;
pub mod check;
pub mod compare;
pub mod mailboxes;
mod unowned;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use anyhow::{Context, bail};
use clap::{Args as ClapArgs, Subcommand};
use prodrome_data::instant::instant_of;
use prodrome_declared::Declared;
use suzatary_base::capability::Clock as _;
use suzatary_google::calendar::{Occurrence, learn_kept};
use suzatary_health::health::plugin::CredentialName;
use suzatary_io_access::http::Ureq;
use suzatary_io_chains::objects::Objects;
use suzatary_io_chains::plugin_store::{How, PluginStore};
use suzatary_io_local::clock::SystemClock;
use suzatary_mail::mail::account::Roster;
use suzatary_os::durable;
use suzatary_os::present::Present as _;
use suzatary_plugin::{Budget, Effects, Fetch, Host, Hosted, Run, Source, Wall};
use suzatary_services::plugin::{Answer, Came, LastRun, Manifest, Role, Roots, admit};
use suzatary_signatures::signatures::Signers;
use suzatary_store::store::{Learnt, learn};

use crate::declared_health::DeclaredHealth;
use crate::instance::{Instance, InstanceEdits};
use crate::wiring::Stores;
use suzatary_services::plugin::Plugins;

/// Where the release's bundles are, when no `--components` names a directory: the box's timer
/// roots `.#suzatary-plugins` and passes it here.
pub const COMPONENTS: &str = "SUZATARY_PLUGINS";

/// The directory the units' roots are linked in, a fetched bundle's among them.
const ROOTS: &str = "SUZATARY_ROOTS";

#[derive(Debug, ClapArgs)]
pub struct Args {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Sync each named plugin into the cache tier. When none is named, sync every declared source,
    /// probe the Drive, and remove the health of connections and devices that are gone. A mail reader or a sink
    /// is refused by name.
    Sync(SyncArgs),
    /// Hold a bundle directory to the host's admission laws offline, over its tapes, and print
    /// its admission record; reads no instance file, store or secret store.
    Check(CheckArgs),
    /// Run an account's mailbox table on the routine ask and print, for each declared folder,
    /// how many messages the answer and the account's maildir share and hold alone, by canonical
    /// hash; exits non-zero when they differ. Lands and keeps nothing.
    Compare(CompareArgs),
    /// Print, one a line, each bundle of the public plugins repository the instance names, as
    /// `<link> <flake output>`: what a deploy and the timer fetch from the binary cache.
    Fetches,
    /// Hold every declared plugin's bundle to its pin and to the host's laws over its tapes:
    /// what a deploy runs before it moves any unit.
    Admit(AdmitArgs),
    /// Print how the calendar stores' copies fall into lines, in numbers alone: no title,
    /// address or name. Writes nothing.
    CalendarCopies,
}

/// Where the declared plugins' bundles are read.
#[derive(Debug, Clone, Default, ClapArgs)]
pub struct Bundles {
    /// The release's bundles: `$SUZATARY_PLUGINS`, else the data root.
    #[arg(long)]
    components: Option<PathBuf>,
    /// The prefix a fetched bundle's link starts with (`<prefix>plugin-<name>/<bundle>`):
    /// `$SUZATARY_ROOTS/`, else the development roots.
    #[arg(long)]
    fetched: Option<PathBuf>,
}

#[derive(Debug, ClapArgs)]
pub struct AdmitArgs {
    #[command(flatten)]
    bundles: Bundles,
    /// The running release's prefix (`$SUZATARY_ROOTS/lock-`). With it, a bundle whose only
    /// difference from its pin is the component's digest, at the contract the running bundle has,
    /// is admitted and re-pinned in the copy `--repin-to` names.
    #[arg(long, requires = "repin_to")]
    live: Option<PathBuf>,
    /// Where to write the instance with each re-pinned component, when any is.
    #[arg(long, requires = "live")]
    repin_to: Option<PathBuf>,
}

#[derive(Debug, ClapArgs)]
pub struct CompareArgs {
    /// The account's address, as the instance file names it.
    #[arg(long)]
    account: String,
}

#[derive(Debug, ClapArgs)]
pub struct CheckArgs {
    /// The bundle's directory: `plugin.toml`, its component, its schema and `tapes/`.
    bundle: PathBuf,
}

#[derive(Debug, ClapArgs)]
pub struct SyncArgs {
    /// The plugins to sync, by name; every source `[[plugins]]` declares when none is named.
    names: Vec<String>,
    #[command(flatten)]
    bundles: Bundles,
}

/// Every plugin named runs even when another's run fails.
pub fn run(path: &Path, args: &Args) -> anyhow::Result<()> {
    match &args.command {
        Command::Sync(args) => sync_all(path, args),
        Command::Check(args) => check::check(&args.bundle),
        Command::Compare(args) => compare::compare(path, &args.account),
        Command::Fetches => admit::fetches(path),
        Command::Admit(args) => admit::admit(path, args),
        Command::CalendarCopies => calendar_copies::print(path),
    }
}

/// A table the timer considers: the source it runs, or the role that no timer runs.
pub(crate) enum Placed {
    /// What loading its bundle came to; a bundle that does not load fails the table.
    Runs(Result<Source, String>),
    Elsewhere(Role),
}

/// `manifest` in the role the accounts and its bundle's world give it; a reader is not loaded.
pub(crate) fn place(
    manifest: &Manifest,
    accounts: &Roster,
    (host, roots): (&Host, &Roots),
) -> Placed {
    if let Some(reader) = Role::reading(manifest.name(), accounts) {
        return Placed::Elsewhere(reader);
    }
    let loaded = bundled::Files::pinned(manifest, roots).and_then(|files| {
        host.load_hosted(manifest.allowed().clone(), &files.component, &files.schema)
            .map_err(|refused| format!("not loaded: {refused}"))
    });
    match loaded {
        Ok(Hosted::Source(source)) => Placed::Runs(Ok(source)),
        Ok(other) => Placed::Elsewhere(Role::in_world(other.world())),
        Err(why) => Placed::Runs(Err(why)),
    }
}

fn sync_all(path: &Path, args: &SyncArgs) -> anyhow::Result<()> {
    let instance = Instance::open(path)?;
    let plugins = &instance.plugins;
    let asked: Vec<&Manifest> = if args.names.is_empty() {
        plugins.manifests.iter().collect()
    } else {
        args.names
            .iter()
            .map(|name| {
                plugins.named(name).with_context(|| {
                    format!("no plugin named {name:?} in {}", instance.path.display())
                })
            })
            .collect::<anyhow::Result<_>>()?
    };
    let roots = roots(&instance, &args.bundles);
    let host = Host::new(Budget::default()).context("starting the plugin host")?;
    let accounts = &instance.mail.accounts;
    let mut chosen: Vec<(&Manifest, Result<Source, String>)> = Vec::new();
    let mut refused: Vec<String> = Vec::new();
    for manifest in asked {
        match place(manifest, accounts, (&host, &roots)) {
            Placed::Elsewhere(role) if !args.names.is_empty() => {
                refused.push(format!("plugin {:?} is {}", manifest.name(), role.runner()));
            }
            Placed::Elsewhere(_) => {}
            Placed::Runs(loaded) => chosen.push((manifest, loaded)),
        }
    }
    if !refused.is_empty() {
        bail!("{}", refused.join("; "));
    }
    let health = instance.source_health();
    if args.names.is_empty() {
        let declared: Vec<&str> = (plugins.manifests.iter())
            .map(|manifest| manifest.name().as_str())
            .collect();
        match unowned::remove_unowned(&plugins.root(), &declared) {
            Ok(0) => {}
            Ok(removed) => {
                println!("plugin: removed the stores of {removed} plugin(s) no longer declared");
            }
            Err(failed) => {
                println!(
                    "plugin: a store of a plugin no longer declared was not removed: {failed}"
                );
            }
        }
        clean_health(&instance, &args.bundles);
        probe_drive(&instance, &health);
    }
    let mut unstored: Vec<String> = Vec::new();
    if chosen.is_empty() {
        println!("plugin: none declared in {}", instance.path.display());
    }
    if !chosen.is_empty() {
        let effects = effects(&instance);
        for (manifest, loaded) in chosen {
            let began = instant_of(SystemClock.now());
            let report = sync(loaded, manifest, plugins, &effects, &health);
            println!("{}", report.line);
            if report.learnt.is_some() {
                for line in calendar_read_back::read_back(&instance, manifest, began) {
                    println!("{line}");
                }
            } else {
                unstored.push(manifest.name().to_string());
            }
        }
    }
    if unstored.is_empty() {
        Ok(())
    } else {
        bail!(
            "plugin sync did not store {}: the lines above say why",
            unstored.join(", ")
        )
    }
}

/// Remove the health of what is no longer declared or trusted. The chains are opened with no key,
/// so nothing here can write them; a register that was not cleaned is a journal line, since no
/// reader shows what is left and the next run cleans again.
fn clean_health(instance: &Instance, bundles: &Bundles) {
    let keyless = Signers::Missing("`plugin sync` writes no chain".to_owned());
    let chains: Vec<Stores> = (instance.chains.iter())
        .map(|chain| Stores::of(chain, &keyless))
        .collect();
    match DeclaredHealth::of(
        instance,
        InstanceEdits::reading(instance, bundles),
        chains.iter(),
    )
    .clean()
    {
        Ok(0) => {}
        Ok(removed) => println!("health: removed {removed} entries of what is no longer connected"),
        Err(failed) => println!("health: the register was not cleaned: {failed}"),
    }
}

/// List every Drive folder the secretary may read and join what came of it into `health`; a
/// register that cannot be written is a journal line, since the next run probes again.
fn probe_drive(instance: &Instance, health: &suzatary_io_local::source_health::Health) {
    use suzatary_services::drive::Drive as _;
    let drive = crate::interpreters::DriveAccess::of(instance);
    let at = instant_of(SystemClock.now());
    let probed = suzatary_services::drive::probe(drive.port(), &drive.allowed_folders(), at);
    if let Err(failed) = health.join(&probed) {
        println!("drive: its probe was not recorded: {failed}");
    }
}

/// Where the release's bundles are: `named`, else `$SUZATARY_PLUGINS`, else the data root.
#[must_use]
pub fn components(instance: &Instance, named: Option<PathBuf>) -> PathBuf {
    named
        .or_else(|| std::env::var_os(COMPONENTS).map(PathBuf::from))
        .unwrap_or_else(|| instance.data().to_path_buf())
}

/// Where each declared plugin's bundle is read, as `bundles` names it or the environment does.
/// The development roots are the scripts' own default, beside the units' roots.
#[must_use]
pub fn roots(instance: &Instance, bundles: &Bundles) -> Roots {
    let fetched = bundles.fetched.clone().unwrap_or_else(|| {
        let roots =
            std::env::var_os(ROOTS).map_or_else(|| instance.paths.roots_dev.clone(), PathBuf::from);
        let mut prefix = roots.into_os_string();
        prefix.push("/");
        PathBuf::from(prefix)
    });
    Roots {
        release: components(instance, bundles.components.clone()),
        fetched,
        data: instance.data().to_path_buf(),
    }
}

/// What a plugin's sync reaches: a transport with no redirect and nothing resolving off the
/// public internet, and the instance's secret store.
#[must_use]
pub fn effects(instance: &Instance) -> Effects {
    Effects {
        http: Arc::new(Ureq::public_only()),
        secrets: Arc::new(instance.secrets()),
        wall: Wall::System,
    }
}

/// The instance's plugin tables, and what a run of one reaches.
#[must_use]
pub fn tables(instance: &Instance) -> suzatary_io_mail::tables::Tables {
    suzatary_io_mail::tables::Tables::new(instance.plugins.manifests.clone(), effects(instance))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub line: String,
    /// What the store learned, or `None` when the run's learning was not stored (a run that
    /// reports nothing stores nothing, and that is stored).
    pub learnt: Option<Learnt>,
}

/// Sync one plugin into `health`; never an error, since whatever went wrong is the report's
/// line and the plugin's health.
#[must_use]
pub fn sync(
    loaded: Result<Source, String>,
    manifest: &Manifest,
    plugins: &Plugins,
    effects: &Effects,
    health: &suzatary_io_local::source_health::Health,
) -> Report {
    let name = manifest.name();
    let at = SystemClock.now();
    let (report, fetches) = sync_once(loaded, manifest, plugins, effects);
    let came = match report.learnt {
        Some(_) => Came::Learnt,
        None => Came::Failed {
            why: report.line.clone(),
        },
    };
    let run = LastRun {
        at: instant_of(at),
        came,
    };
    if let Err(err) = health.join(&run.health(manifest.allowed(), &fetches)) {
        eprintln!("plugin {name}: its health was not recorded: {err}");
    }
    report
}

/// One run of `manifest`'s plugin, and the fetches it made under a declared credential.
fn sync_once(
    loaded: Result<Source, String>,
    manifest: &Manifest,
    plugins: &Plugins,
    effects: &Effects,
) -> (Report, Vec<(CredentialName, Answer)>) {
    let name = manifest.name();
    let failed = |why: String| {
        let line = format!("plugin {name}: {why}");
        (Report { line, learnt: None }, Vec::new())
    };
    let source = match loaded {
        Ok(source) => source,
        Err(why) => return failed(why),
    };
    // Held until the run's writes end, so no sync at another schema empties the store under it.
    let place = PluginStore::at(plugins.store(name));
    let begun = match place.begin(source.schema()) {
        Ok(begun) => begun,
        Err(err) => return failed(format!("its store could not begin: {err}")),
    };
    let cursor = match begun.how() {
        // A store begun afresh holds nothing its cursor says was learned, so the run starts
        // from no cursor and reports everything in its window again.
        How::Afresh => None,
        How::Kept => match std::fs::read(place.cursor()).present() {
            Ok(cursor) => cursor,
            Err(err) => return failed(format!("its cursor could not be read: {err}")),
        },
    };
    let store = begun.store();
    let run = source.sync(effects, cursor.as_deref());
    for said in &run.said {
        eprintln!("plugin {name} said: {said}");
    }
    let fetches: Vec<(CredentialName, Answer)> = run.fetches.iter().filter_map(link).collect();
    let (learnt, what) = match learned(&source, store, &place.cursor(), &run) {
        Ok((learnt, what)) => (Some(learnt), what),
        Err(what) => (None, what),
    };
    let links: Vec<String> = fetches
        .iter()
        .map(|(link, answer)| match answer {
            Answer::Status(status) => format!("{link} {status}"),
            Answer::Refused(why) => format!("{link} refused ({why})"),
        })
        .collect();
    let line = format!(
        "plugin {name}: {what}; links: {}",
        if links.is_empty() {
            "none fetched".to_owned()
        } else {
            links.join(", ")
        },
    );
    (Report { line, learnt }, fetches)
}

/// Admit and learn the run's items, then save its cursor: what was learnt and the line's opening
/// clause, or, when nothing was stored, only the clause. A run with an item its schema refuses
/// learns nothing and keeps its old cursor, so the next run asks again.
fn learned(
    source: &Source,
    store: &Objects<Declared>,
    cursor: &Path,
    run: &Run,
) -> Result<(Learnt, String), String> {
    let synced = run
        .result
        .as_ref()
        .map_err(|failed| format!("the run failed: {failed}"))?;
    let events = synced
        .items
        .iter()
        .map(|item| admit(source.schema(), source.allowed().name(), item))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|refused| format!("refused an item: {refused}"))?;
    let (learnt, unread) = if Occurrence::reads(source.schema()) {
        learn_kept(store, &events).map(|kept| (kept.learnt, kept.unread))
    } else {
        learn(store, events).map(|learnt| (learnt, 0))
    }
    .map_err(|err| format!("its store refused: {err}"))?;
    let what = format!(
        "{} item{}, {} written, {} known{}",
        synced.items.len(),
        suzatary_base::spelling::plural(synced.items.len(), "", "s"),
        learnt.written,
        learnt.known,
        match unread {
            0 => String::new(),
            unread => format!(", {unread} the calendar cannot read left out"),
        },
    );
    match durable::replace(cursor, &synced.cursor, durable::Mode::Readable) {
        Ok(()) => Ok((learnt, what)),
        // Learnt and not saved: the next run reports the same items again and learns nothing.
        Err(err) => Ok((learnt, format!("{what}, its cursor unsaved ({err})"))),
    }
}

/// A fetch under the declared credential it named; none for a fetch that named none.
fn link(fetch: &Fetch) -> Option<(CredentialName, Answer)> {
    let answer = match &fetch.outcome {
        Ok(status) => Answer::Status(*status),
        Err(refusal) => Answer::Refused(refusal.clone()),
    };
    Some((fetch.credential.clone()?, answer))
}
