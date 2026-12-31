//! The core journeys, `web/e2e/journeys.test.ts`, over a copy of the stores: one run, which a
//! deploy makes of the bundle the units serve and the live half of the gate of HEAD's.

use crate::Error;
use crate::data_tree::DataTree;
use crate::error::io;
use crate::supervisor::{Cut, Status, Supervisor};
use std::ffi::OsString;
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

/// The seconds a run takes at most, unless a deploy is told otherwise.
pub(crate) const BOUND: u64 = 480;

/// A copy of a served data tree and of each chain kept outside it, the only stores a
/// [`Journeys`] run takes. It is made in a directory that did not exist, so it is never the tree
/// it copies, and its instance file names the copy wherever the served one named the tree or
/// such a chain. A link stays the link it was, and the writing server refuses a store that one
/// leads out of the copy.
pub(crate) struct StoresCopy(PathBuf);

impl StoresCopy {
    /// `tree` copied into the new directory `dir`/copy, its instance file included as a file.
    /// `copy_file_range` shares extents where the file system can. Left out: the repository, each
    /// store's record of heads (the copy takes no lock), and the keys of the lines' words and the
    /// cards' values.
    pub(crate) fn of(tree: &DataTree, dir: &Path) -> Result<StoresCopy, Error> {
        let to = dir.join("copy");
        // The copy holds the owner's words.
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(&to)
            .map_err(io(&to))?;
        copy_tree(tree.root(), &to)?;
        let instance = to.join("instance.toml");
        // A link into the served tree would carry a write back to it.
        if instance.symlink_metadata().is_ok() {
            std::fs::remove_file(&instance).map_err(io(&instance))?;
        }
        // A public chain may be a clone of its own beside the tree.
        let real = tree.root().canonicalize().map_err(io(tree.root()))?;
        let mut outside = Vec::new();
        for (name, store) in tree.chains() {
            if store.is_dir() && !store.canonicalize().map_err(io(store))?.starts_with(&real) {
                let held = to.join("outside-chains").join(name);
                copy_tree(store, &held)?;
                outside.push((name.as_str(), held));
            }
        }
        let served = std::fs::read_to_string(tree.instance()).map_err(io(tree.instance()))?;
        let text = repointed(&served, tree.root(), &to, &outside)?;
        std::fs::write(&instance, text).map_err(io(&instance))?;
        Ok(StoresCopy(to))
    }
}

/// The instance file `text` with every absolute path under `from` moved to the same place under
/// `to`: a relative one follows the file, an absolute one would still name the served tree. Each
/// chain of `outside` is named where the copy holds it.
fn repointed(
    text: &str,
    from: &Path,
    to: &Path,
    outside: &[(&str, PathBuf)],
) -> Result<String, Error> {
    fn walk(item: &mut toml_edit::Value, moved: &impl Fn(&str) -> Option<String>) {
        match item {
            toml_edit::Value::String(named) => {
                if let Some(path) = moved(named.value()) {
                    let decor = named.decor().clone();
                    *item = path.into();
                    *item.decor_mut() = decor;
                }
            }
            toml_edit::Value::Array(all) => all.iter_mut().for_each(|one| walk(one, moved)),
            toml_edit::Value::InlineTable(all) => {
                all.iter_mut().for_each(|(_, one)| walk(one, moved));
            }
            toml_edit::Value::Integer(_)
            | toml_edit::Value::Float(_)
            | toml_edit::Value::Boolean(_)
            | toml_edit::Value::Datetime(_) => {}
        }
    }
    fn table(all: &mut dyn toml_edit::TableLike, moved: &impl Fn(&str) -> Option<String>) {
        for (_, item) in all.iter_mut() {
            match item {
                toml_edit::Item::Value(value) => walk(value, moved),
                toml_edit::Item::Table(inner) => table(inner, moved),
                toml_edit::Item::ArrayOfTables(each) => {
                    each.iter_mut().for_each(|inner| table(inner, moved));
                }
                toml_edit::Item::None => {}
            }
        }
    }
    // The root may be spelt through a link or a `..`; both spellings are the served tree.
    let real = from.canonicalize().map_err(io(from))?;
    let moved = |named: &str| {
        let path = Path::new(named);
        let under = path
            .strip_prefix(from)
            .or_else(|_| path.strip_prefix(&real))
            .ok()?;
        Some(to.join(under).display().to_string())
    };
    let mut doc: toml_edit::DocumentMut = text
        .parse()
        .map_err(|e| Error::Malformed(format!("the instance file: {e}")))?;
    table(doc.as_table_mut(), &moved);
    let held = |chain: &mut dyn toml_edit::TableLike| {
        let name = chain.get("name").and_then(toml_edit::Item::as_str);
        if let Some((_, at)) = outside.iter().find(|(held, _)| Some(*held) == name) {
            chain.insert("events", toml_edit::value(at.display().to_string()));
        }
    };
    match doc.get_mut("chains") {
        Some(toml_edit::Item::ArrayOfTables(all)) => {
            all.iter_mut().for_each(|chain| held(chain));
        }
        Some(toml_edit::Item::Value(toml_edit::Value::Array(all))) => all
            .iter_mut()
            .filter_map(toml_edit::Value::as_inline_table_mut)
            .for_each(|chain| held(chain)),
        Some(toml_edit::Item::None | toml_edit::Item::Table(_) | toml_edit::Item::Value(_))
        | None => {}
    }
    Ok(doc.to_string())
}

fn left_out(name: &str) -> bool {
    matches!(name, ".git" | ".heads")
        || name.ends_with("-lines-keys")
        || name.ends_with("-card-keys")
}

fn copy_tree(from: &Path, to: &Path) -> Result<(), Error> {
    std::fs::create_dir_all(to).map_err(io(to))?;
    for entry in std::fs::read_dir(from).map_err(io(from))? {
        let entry = entry.map_err(io(from))?;
        if entry.file_name().to_str().is_some_and(left_out) {
            continue;
        }
        let (source, target) = (entry.path(), to.join(entry.file_name()));
        let kind = entry.file_type().map_err(io(&source))?;
        if kind.is_symlink() {
            let link = std::fs::read_link(&source).map_err(io(&source))?;
            std::os::unix::fs::symlink(link, &target).map_err(io(&target))?;
        } else if kind.is_dir() {
            copy_tree(&source, &target)?;
        } else {
            std::fs::copy(&source, &target).map_err(io(&target))?;
        }
    }
    Ok(())
}

/// Whether a variable changes what `web-e2e.sh` runs.
fn knob(name: &str) -> bool {
    name.starts_with("SUZATARY_E2E_")
        || name.starts_with("E2E_")
        || matches!(name, "SUZATARY_FIXTURE_BIN" | "SUZATARY_KEEP_SCRATCH")
}

/// The bundle a run reads.
pub(crate) enum Bundle {
    /// The checkout's `web/dist`, built from it by the caller.
    Built,
    /// The bundle at this path.
    Served(PathBuf),
}

/// One run of the journeys.
pub(crate) struct Journeys<'a> {
    pub(crate) copy: &'a StoresCopy,
    pub(crate) bundle: Bundle,
    /// An older release's bundle, a page of which journey 6 deploys `bundle` under.
    pub(crate) before: PathBuf,
    /// The checkout whose journeys and scripts run.
    pub(crate) checkout: &'a Path,
    /// A directory of the caller's for the run's temporary files, state and log.
    pub(crate) scratch: &'a Path,
    /// `VAR=path` for the fixture and each web input, where the run is not to inherit them.
    pub(crate) inputs: Vec<OsString>,
    /// In seconds.
    pub(crate) bound: u64,
}

/// How a run ended, read from `web-e2e.sh`'s status and words.
pub(crate) enum Verdict {
    Green {
        journeys: usize,
    },
    Red(Vec<Red>),
    /// No journey was red, and the run failed or ran none: why.
    Unrun(String),
    /// The bound cut the run with no journey red: it was slow, not broken.
    OutOfTime {
        journeys: usize,
    },
}

/// A red journey.
pub(crate) struct Red {
    /// Its test's title.
    pub(crate) name: String,
    /// The first line of its failure, which names the tap. It may quote the copy's words.
    failure: Option<String>,
}

impl Verdict {
    /// The run's line, said of a run that took `seconds` of a bound of `bound`; an error is a run
    /// that is not green.
    pub(crate) fn report(&self, seconds: u64, bound: u64) -> Result<String, Error> {
        let red = |why: &str| Error::Said(format!("journeys-live: red after {seconds}s: {why}"));
        match self {
            Verdict::Green { journeys } => Ok(format!(
                "journeys-live: green {journeys} journeys {seconds}s"
            )),
            Verdict::Red(journeys) => {
                let each: Vec<String> = journeys
                    .iter()
                    .map(|r| {
                        let failure = r.failure.as_deref().unwrap_or("(words above)");
                        format!("{}: {failure}", r.name)
                    })
                    .collect();
                Err(red(&each.join("\n  ")))
            }
            Verdict::Unrun(why) => Err(red(why)),
            Verdict::OutOfTime { journeys } => Err(Error::Said(format!(
                "journeys-live: out of time after {seconds}s, {journeys} journeys green, 0 failed \
                 (the bound is {bound}s)"
            ))),
        }
    }

    /// What a row of the gate's table adds of a run that is not green: names, and none of the
    /// copy's words.
    pub(crate) fn row(&self) -> Option<String> {
        match self {
            Verdict::Green { .. } => None,
            Verdict::Red(journeys) => Some(
                journeys
                    .iter()
                    .map(|r| r.name.as_str())
                    .collect::<Vec<_>>()
                    .join("; "),
            ),
            Verdict::Unrun(_) => Some("no journey red, and none ran to the end".into()),
            Verdict::OutOfTime { .. } => Some("out of time".into()),
        }
    }
}

impl Journeys<'_> {
    /// The run, through `env`: a command whose arguments so far end in the program `env`. An
    /// error is a signal or a run that could not be supervised; every other end is a verdict.
    ///
    /// The server is the app's `.#suzatary-fixture` over a scratch store on a loopback port: the
    /// units' `.#suzatary` refuses a loopback tab at its door and compiles neither the scripted
    /// model nor the build file the journeys need, and adding them would add a write path.
    pub(crate) fn run(&self, mut env: Command) -> Result<Verdict, Error> {
        for made in ["tmp", "state"] {
            let made = self.scratch.join(made);
            std::fs::create_dir_all(&made).map_err(io(&made))?;
        }
        // A knob left in the caller's shell would run part of the journeys, or another binary.
        for (name, _) in std::env::vars_os() {
            if name.to_str().is_some_and(knob) {
                env.env_remove(name);
            }
        }
        // The run is told where the stores are by the copy alone.
        for unset in ["XDG_RUNTIME_DIR", "SUZATARY_INSTANCE", "SUZATARY_DATA_TREE"] {
            env.args(["-u", unset]);
        }
        env.arg(pair("TMPDIR", &self.scratch.join("tmp")))
            .arg(pair("XDG_STATE_HOME", &self.scratch.join("state")))
            .arg(pair("SUZATARY_E2E_COPY", &self.copy.0))
            .arg("SUZATARY_E2E_FIXTURES=proposed before copy")
            .arg(pair("SUZATARY_E2E_BEFORE", &self.before));
        let serving = match &self.bundle {
            Bundle::Built => PathBuf::new(),
            Bundle::Served(serving) => {
                // The checkout's own build is not the bundle under test, which is copied after
                // the generated sources, since `web-e2e.sh` refuses one older than they are.
                let dist = self.checkout.join("web/dist");
                match std::fs::remove_dir_all(&dist) {
                    Err(source) if source.kind() != std::io::ErrorKind::NotFound => {
                        return Err(Error::Io { path: dist, source });
                    }
                    Err(_) | Ok(()) => {}
                }
                serving.clone()
            }
        };
        env.args(&self.inputs)
            .args(["bash", "-c"])
            .arg(
                r#"root="$PWD" && . scripts/web-inputs.sh &&
                { [[ -z "$1" ]] || cp -rL --no-preserve=mode "$1" web/dist; } &&
                exec scripts/web-e2e.sh journeys"#,
            )
            .arg("journeys")
            .arg(serving)
            .current_dir(self.checkout);
        let log = self.scratch.join("journeys.log");
        let mut runner =
            Supervisor::new().map_err(|e| Error::Unrun(format!("the journeys' runner: {e}")))?;
        let bound = Some(Duration::from_secs(self.bound));
        let (status, cut) = runner.run(env, &log, bound, |_| {});
        let said = std::fs::read_to_string(&log).map_err(io(&log))?;
        Ok(match cut {
            Some(Cut::Signal(signal)) => return Err(Error::Stopped(signal.as_raw())),
            Some(Cut::Bound) => match tally(&said) {
                (_, red) if !red.is_empty() => Verdict::Red(red),
                (green, _) => Verdict::OutOfTime { journeys: green },
            },
            None => read(status, &said),
        })
    }
}

/// `name=path`, an argument of `env`.
pub(crate) fn pair(name: &str, path: &Path) -> OsString {
    let mut pair = OsString::from(name);
    pair.push("=");
    pair.push(path);
    pair
}

/// `train journeys`: the journeys of this checkout, over a copy of the stores it is asked about,
/// against the bundle built in its `web/dist`, the fixture and web inputs of its environment, and
/// the older bundle at `SUZATARY_E2E_BEFORE`. The live half's `journeys-live` step builds them all
/// first, outside this run's bound.
pub(crate) fn here() -> Result<(), Error> {
    let checkout = crate::git::top()?;
    let Some(tree) = DataTree::asked(&checkout, None)? else {
        eprintln!("journeys-live: skipped: no instance file");
        return Ok(());
    };
    let Some(before) = std::env::var_os("SUZATARY_E2E_BEFORE") else {
        return Err(Error::Usage(
            "SUZATARY_E2E_BEFORE names the older bundle (scripts/before-web.sh)".into(),
        ));
    };
    let scratch = crate::scratch::Scratch::new()?;
    let copy = StoresCopy::of(&tree, scratch.path())?;
    let started = std::time::Instant::now();
    let verdict = Journeys {
        copy: &copy,
        bundle: Bundle::Built,
        before: before.into(),
        checkout: &checkout,
        scratch: scratch.path(),
        inputs: Vec::new(),
        bound: BOUND,
    }
    .run(Command::new("env"))?;
    if let (Some(words), Some(row)) = (verdict.row(), std::env::var_os("SUZATARY_GATE_ROW")) {
        let row = PathBuf::from(row);
        std::fs::write(&row, words).map_err(io(&row))?;
    }
    eprintln!("{}", verdict.report(started.elapsed().as_secs(), BOUND)?);
    Ok(())
}

/// The verdict `web-e2e.sh` gave, from its status and the lines of node's spec reporter that its
/// durations also read: `✔ journeys: <name> (<ms>ms)` per green journey, and `✖ journeys: …` per
/// red one, which the summary at the end repeats with its failure's first line indented below.
fn read(status: Status, said: &str) -> Verdict {
    let (green, red) = tally(said);
    match (status, red.is_empty(), green) {
        (_, false, _) => Verdict::Red(red),
        (Status::Read(0), true, journeys @ 1..) => Verdict::Green { journeys },
        (Status::Read(code), true, journeys) => Verdict::Unrun(format!(
            "scripts/web-e2e.sh exited {code} with {journeys} journeys green and none red (its \
             words above)"
        )),
        (Status::Unread, true, _) => {
            Verdict::Unrun("scripts/web-e2e.sh did not start or was not reaped".into())
        }
    }
}

/// How many journeys were green and each red one, as `read` names them.
fn tally(said: &str) -> (usize, Vec<Red>) {
    let lines: Vec<&str> = said.lines().collect();
    let name = |line: &str| {
        line.rsplit_once(" (")
            .filter(|(_, ms)| ms.ends_with("ms)"))
            .map_or(line, |(name, _)| name)
            .to_owned()
    };
    let mut green: Vec<String> = Vec::new();
    let mut red: Vec<Red> = Vec::new();
    for (at, line) in lines.iter().enumerate() {
        if let Some(journey) = line.strip_prefix("✔ journeys: ").map(name)
            && !green.contains(&journey)
        {
            green.push(journey);
        }
        if let Some(journey) = line.strip_prefix("✖ journeys: ").map(name) {
            let failure = lines
                .get(at + 1)
                .filter(|next| next.starts_with("  "))
                .map(|next| next.trim().to_owned());
            match red.iter_mut().find(|known| known.name == journey) {
                Some(known) => known.failure = failure.or(known.failure.take()),
                None => red.push(Red {
                    name: journey,
                    failure,
                }),
            }
        }
    }
    (green.len(), red)
}

#[cfg(test)]
mod tests {
    use super::{DataTree, StoresCopy};

    #[test]
    fn a_copy_names_itself_where_the_served_instance_file_named_the_stores() {
        let scratch = crate::scratch::Scratch::new().expect("a scratch directory");
        let tree = scratch.path().join("tree");
        for made in [".git", "events", "inbox"] {
            std::fs::create_dir_all(tree.join(made)).expect("a directory");
        }
        let beside = scratch.path().join("clone");
        std::fs::create_dir_all(beside.join("store")).expect("a directory");
        std::fs::write(beside.join("store/object"), "a word").expect("writes");
        let served = tree.display();
        let file = tree.join("instance.toml");
        let text = format!(
            "data = \"{served}\"\n[secretary]\ninbox = \"{served}/inbox\" # the inbox\n\
             [[chains]]\nname = \"life\"\nevents = \"{served}/events\"\n\
             [[chains]]\nname = \"open\"\nevents = \"{}/store\"\n",
            beside.display()
        );
        std::fs::write(&file, text).expect("writes");

        let dir = scratch.path().join("run");
        std::fs::create_dir(&dir).expect("a directory");
        let copy =
            StoresCopy::of(&DataTree::parse(&file).expect("a data tree"), &dir).expect("copied");

        let text = std::fs::read_to_string(copy.0.join("instance.toml")).expect("reads");
        assert!(!text.contains(&served.to_string()), "{text}");
        assert!(text.contains("/inbox\" # the inbox"), "{text}");
        assert!(!text.contains(&beside.display().to_string()), "{text}");
        assert!(
            copy.0.join("outside-chains/open/object").is_file(),
            "{text}"
        );
    }
}
