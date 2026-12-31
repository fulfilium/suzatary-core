//! The merge gate: its step table (`table`), what decides which steps a run or a change runs, the
//! passes it keeps (`kept`) and the run of its steps (`run`), reached by `train merge-gate`
//! (`verb`), which `scripts/merge-gate.sh` runs.

mod annotations;
mod kept;
pub mod places;
mod run;
pub mod spec;
pub mod table;
pub mod units;
mod verb;

use crate::{Error, Half, git, process};
use places::Place;
use spec::{Spec, under};
use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::Path;
pub(crate) use verb::{Asked, run};

/// The environment a step runs in.
pub(crate) type Env = BTreeMap<OsString, OsString>;

/// The table's own module: every step reads it, as it reads `scripts/merge-gate.sh`.
pub(crate) const TABLE: &[&str] = &["app/tooling/src/steps.rs", "app/tooling/src/steps"];

/// A half's lanes run side by side; a lane runs its steps one after another.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Lane {
    Check,
    Tests,
    Web,
    /// Runs last and alone: the browser suite's waits are budgets judged on an idle machine.
    Quiet,
    Nix,
    History,
    LivePins,
    LiveAll,
    LiveGuards,
    LiveWeb,
    Deploy,
}

impl Lane {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Lane::Check => "check",
            Lane::Tests => "tests",
            Lane::Web => "web",
            Lane::Quiet => "quiet",
            Lane::Nix => "nix",
            Lane::History => "history",
            Lane::LivePins => "live-pins",
            Lane::LiveAll => "live-all",
            Lane::LiveGuards => "live-guards",
            Lane::LiveWeb => "live-web",
            Lane::Deploy => "deploy",
        }
    }
}

/// What a step reads beside the tree.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Beside {
    /// The owner's stores.
    Stores,
    /// The commits since the merge base.
    History,
    /// Nix outputs GitHub's runners or the publication run may have built.
    Runners,
}

impl Beside {
    pub(crate) fn name(self) -> &'static str {
        match self {
            Beside::Stores => "stores",
            Beside::History => "history",
            Beside::Runners => "runners",
        }
    }
}

/// A part of a list of paths: listed, or read from the checkout.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Listed(&'static [&'static str]),
    /// The paths that stand at a place.
    At(Place),
    /// Each `app/<member>/<entry>` but the script guards', the testkit's and the manifests.
    OtherMembers,
    /// The files of the `all` target's live modules.
    LiveModules,
}

/// A step's paths of the tree, its parts resolved in a checkout.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Paths {
    All,
    AllBut(&'static [Part]),
    Only(&'static [Part]),
}

/// The directories of web test files, each file a unit.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TestDir {
    /// `web/test`
    Test,
    /// `web/e2e`: the scenes, each kept also by what its tabs fetched.
    E2e,
}

impl TestDir {
    pub(crate) fn dir(self) -> &'static str {
        match self {
            TestDir::Test => "web/test",
            TestDir::E2e => "web/e2e",
        }
    }
}

/// A step kept per unit, each by what it reads; a step whose units cannot be read runs whole.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Units {
    /// Each workspace member, reading its own and its dependencies' directories.
    Crates,
    /// Each test file, reading what its imports reach and web-inputs' outputs it loads.
    Files(TestDir),
}

/// How a step's pass is kept.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reads {
    Paths(Paths),
    /// By its paths and by the content of web-inputs' outputs, planned as it starts.
    Loads(Paths),
    Units(Units),
    /// Never: it reads beside the tree what no key names, so it runs every time.
    Unkept,
}

/// What a step reads of `scripts/`: all of it, or the gate's own and those it names.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scripts {
    Every,
    Runs(&'static [&'static [&'static str]]),
}

/// A step's command, run by the gate's shell, which defines the functions it names.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Command {
    Words(&'static [&'static str]),
    /// The `all` target filtered to `table::LIVE_MODULES`.
    LiveModules,
    /// The guards filtered to `table::BOX_GUARDS`.
    BoxGuards,
}

impl Command {
    #[must_use]
    pub fn words(self) -> Vec<String> {
        let (head, tail): (&[&str], Vec<String>) = match self {
            Command::Words(words) => (words, Vec::new()),
            Command::LiveModules => (
                &[
                    "cargo_app",
                    "test",
                    "-q",
                    "--workspace",
                    "--test",
                    "all",
                    "--",
                ],
                table::LIVE_MODULES
                    .iter()
                    .map(|m| format!("{m}::"))
                    .collect(),
            ),
            Command::BoxGuards => (
                &["cargo_app", "test", "-q", "--workspace", "--test", "guards"],
                ["--test", "script-guards", "--", "--exact"]
                    .iter()
                    .chain(table::BOX_GUARDS)
                    .map(|w| (*w).to_owned())
                    .collect(),
            ),
        };
        head.iter().map(|w| (*w).to_owned()).chain(tail).collect()
    }
}

/// A path a directory's units read with no import naming it: every unit, or one test file.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shared {
    Every(&'static str),
    One(&'static str, &'static str),
}

/// An output of web-inputs: the variable that names its store path, its Nix output in the
/// optimised build and in the development build, and the tree entry (a path no checkout holds) a
/// pass is keyed by.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct WebOutput {
    pub(crate) var: &'static str,
    pub(crate) output: &'static str,
    pub(crate) development: &'static str,
    pub(crate) entry: &'static str,
}

impl WebOutput {
    const fn new(var: &'static str, output: &'static str, entry: &'static str) -> WebOutput {
        WebOutput {
            var,
            output,
            development: output,
            entry,
        }
    }

    const fn developed(self, development: &'static str) -> WebOutput {
        WebOutput {
            development,
            ..self
        }
    }
}

/// One step of the gate.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Step {
    pub half: Half,
    pub name: &'static str,
    pub lane: Lane,
    pub reads: Reads,
    /// Empty: nothing.
    pub beside: &'static [Beside],
    pub scripts: Scripts,
    pub command: Command,
}

impl Step {
    const fn running(self, scripts: Scripts) -> Step {
        Step { scripts, ..self }
    }

    const fn half(self, half: Half) -> Step {
        Step { half, ..self }
    }

    /// The step by its name.
    pub fn named(name: &str) -> Result<&'static Step, Error> {
        table::STEPS
            .iter()
            .find(|s| s.name == name)
            .ok_or_else(|| Error::Usage(format!("{name} is no step of the merge gate")))
    }

    /// Whether it is kept by the content of web-inputs' outputs, planned as it starts.
    #[must_use]
    pub fn loads_outputs(&self) -> bool {
        matches!(self.reads, Reads::Loads(_) | Reads::Units(Units::Files(_)))
    }

    /// `spec` as this step reads it: of `scripts/`, only the gate's own and those it runs when it
    /// names them, and the table always.
    pub(crate) fn own(&self, spec: Spec) -> Spec {
        let spec = match self.scripts {
            Scripts::Every => spec,
            Scripts::Runs(groups) => spec.running(
                table::GATE_SCRIPTS
                    .iter()
                    .chain(groups.iter().copied().flatten())
                    .map(|s| format!("scripts/{s}"))
                    .collect(),
            ),
        };
        spec.reading(TABLE)
    }

    /// The paths it reads as one unit, before [`Step::own`]: a unit step's when its units cannot
    /// be read. None for an unkept step.
    pub(crate) fn whole(&self, checkout: &Checkout) -> Option<Spec> {
        match self.reads {
            Reads::Paths(paths) | Reads::Loads(paths) => Some(checkout.spec(paths)),
            Reads::Units(Units::Crates) => Some(Spec::AllBut {
                skips: units_base(Units::Crates)
                    .into_iter()
                    .filter(|p| !table::CRATE_READS.iter().any(|(_, d)| under(p, d)))
                    .collect(),
                but: Vec::new(),
            }),
            Reads::Units(Units::Files(TestDir::Test)) => Some(checkout.spec(table::WEB)),
            Reads::Units(Units::Files(TestDir::E2e)) => Some(Spec::All),
            Reads::Unkept => None,
        }
    }

    /// What its pass is kept by as one unit: what `--list` shows. None for an unkept step.
    #[must_use]
    pub fn kept_by(&self, checkout: &Checkout) -> Option<Spec> {
        self.whole(checkout).map(|spec| self.own(spec))
    }

    /// The paths its units read together, as [`Step::own`] reads them: each skips its kind's
    /// base but the paths a unit declares. A scene's here reads all of `app`, more than the
    /// served crates, so `--affected` runs no cargo. None for an unkept step.
    pub(crate) fn as_one(&self, checkout: &Checkout) -> Option<Spec> {
        let spec = match self.reads {
            Reads::Units(units @ Units::Files(dir)) => {
                let skips = units_base(units);
                let but = table::shared(dir)
                    .iter()
                    .filter_map(|s| match s {
                        Shared::Every(p) => {
                            skips.iter().any(|d| under(p, d)).then(|| (*p).to_owned())
                        }
                        Shared::One(..) => None,
                    })
                    .collect();
                Spec::AllBut { skips, but }
            }
            Reads::Units(Units::Crates) | Reads::Paths(_) | Reads::Loads(_) | Reads::Unkept => {
                self.whole(checkout)?
            }
        };
        Some(self.own(spec))
    }
}

/// What every unit of a kind skips unless it declares the path.
#[must_use]
pub fn units_base(units: Units) -> Vec<String> {
    let unbuilt = places::at(Place::Unbuilt);
    let of_kind: Vec<&str> = match units {
        Units::Crates => places::at(Place::Web).collect(),
        Units::Files(TestDir::Test) => vec!["app"],
        // A scene runs the server: `units::of` adds what of `app` the server is not built from.
        Units::Files(TestDir::E2e) => Vec::new(),
    };
    unbuilt.chain(of_kind).map(str::to_owned).collect()
}

/// The checkout's tracked paths.
pub fn tracked(root: &Path) -> Result<Vec<String>, Error> {
    let listed = process::out(&mut git::at(root, &["ls-files", "-z"]))?;
    Ok(listed.split_terminator('\0').map(str::to_owned).collect())
}

/// What the parts that read the checkout name in it, read once.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Checkout {
    other_members: Vec<String>,
}

impl Checkout {
    /// The checkout at `root`.
    pub fn read(root: &Path) -> Result<Checkout, Error> {
        let tracked = tracked(root)?;
        let other_members: BTreeSet<String> = tracked
            .iter()
            .filter_map(|path| {
                let parts: Vec<&str> = path.split('/').collect();
                (parts.len() > 2
                    && parts[0] == "app"
                    && !table::SCRIPT_GUARDS_MEMBERS.contains(&parts[1])
                    && parts[2] != "Cargo.toml")
                    .then(|| parts[..3].join("/"))
            })
            .collect();
        Ok(Checkout {
            other_members: other_members.into_iter().collect(),
        })
    }

    fn part(&self, part: Part) -> Vec<String> {
        match part {
            Part::Listed(paths) => paths.iter().map(|p| (*p).to_owned()).collect(),
            Part::At(place) => places::at(place).map(str::to_owned).collect(),
            Part::OtherMembers => self.other_members.clone(),
            Part::LiveModules => table::LIVE_MODULES
                .iter()
                .map(|m| format!("app/cli/tests/{m}.rs"))
                .collect(),
        }
    }

    pub(crate) fn spec(&self, paths: Paths) -> Spec {
        let all = |parts: &[Part]| parts.iter().flat_map(|p| self.part(*p)).collect();
        match paths {
            Paths::All => Spec::All,
            Paths::AllBut(parts) => Spec::AllBut {
                skips: all(parts),
                but: Vec::new(),
            },
            Paths::Only(parts) => Spec::Only(all(parts)),
        }
    }
}

/// The halves a run gates.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Halves {
    Both,
    One(Half),
}

impl Halves {
    pub(crate) fn holds(self, half: Half) -> bool {
        match self {
            Halves::Both => true,
            Halves::One(one) => one == half,
        }
    }
}

/// Whether a run runs a step, or why not.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Choice {
    Runs,
    Skipped(Skip),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Skip {
    OtherHalf,
    /// `--steps` names other steps.
    Unnamed,
    /// A deploy's live half, where the deploy runs this step itself at its end.
    DeploysOwn,
}

/// Who runs the gate.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Caller {
    /// A person, a program or the nightly.
    Gate,
    /// `train deploy`, before its lock moves.
    Deploy,
}

/// The steps a run chose: its halves, and of them the steps `--steps` names, or all.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Selection {
    halves: Halves,
    named: Vec<String>,
    caller: Caller,
}

impl Selection {
    /// Refused when a name is no step of the halves chosen.
    pub(crate) fn of(halves: Halves, named: Vec<String>) -> Result<Selection, Error> {
        if let Some(name) = named.iter().find(|n| {
            !table::STEPS
                .iter()
                .any(|s| s.name == n.as_str() && halves.holds(s.half))
        }) {
            let half = match halves {
                Halves::Both => "tree live",
                Halves::One(half) => half.name(),
            };
            return Err(Error::Usage(format!(
                "--steps names {name}, which is no step of the {half} half"
            )));
        }
        Ok(Selection {
            halves,
            named,
            caller: Caller::Gate,
        })
    }

    /// The same selection, run by `caller`.
    pub(crate) fn run_by(self, caller: Caller) -> Selection {
        Selection { caller, ..self }
    }

    pub(crate) fn choice(&self, step: &Step) -> Choice {
        if !self.halves.holds(step.half) {
            Choice::Skipped(Skip::OtherHalf)
        } else if self.caller == Caller::Deploy && step.name == table::DEPLOY_RUNS {
            Choice::Skipped(Skip::DeploysOwn)
        } else if self.named.is_empty() || self.named.iter().any(|n| n == step.name) {
            Choice::Runs
        } else {
            Choice::Skipped(Skip::Unnamed)
        }
    }

    pub(crate) fn halves(&self) -> Halves {
        self.halves
    }
}

/// Why a change moves a step's verdict.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Moved {
    /// It reads beside the tree, which no change names.
    Beside,
    /// It reads this changed path.
    Reads(String),
}

/// Each chosen step whose verdict a change of `changed` can move: one that reads a changed path,
/// or reads beside the tree. A step kept by web-inputs' outputs also reads what builds them, since
/// a change cannot tell whether they moved.
pub(crate) fn affected(
    selection: &Selection,
    checkout: &Checkout,
    changed: &[String],
) -> Vec<(&'static str, Moved)> {
    let first =
        |spec: Option<Spec>| spec.and_then(|spec| changed.iter().find(|p| spec.reads(p)).cloned());
    let maker = table::STEPS
        .iter()
        .find(|s| s.name == table::OUTPUTS_MAKER)
        .and_then(|s| s.as_one(checkout));
    table::STEPS
        .iter()
        .filter(|step| selection.choice(step) == Choice::Runs)
        .filter_map(|step| {
            let moved = match step.reads {
                Reads::Unkept => Some(Moved::Beside),
                Reads::Paths(_) | Reads::Loads(_) | Reads::Units(_) => first(step.as_one(checkout))
                    .or_else(|| step.loads_outputs().then(|| first(maker.clone())).flatten())
                    .map(Moved::Reads),
            };
            moved.map(|m| (step.name, m))
        })
        .collect()
}

/// The tracked paths outside `app/` that no chosen step reads. Cargo reads every member's layout, so
/// nothing under `app/` is one.
pub(crate) fn unread(
    selection: &Selection,
    checkout: &Checkout,
    tracked: Vec<String>,
) -> Vec<String> {
    let chosen = |step: &&Step| selection.choice(step) == Choice::Runs;
    let specs: Option<Vec<Spec>> = table::STEPS
        .iter()
        .filter(chosen)
        .map(|step| step.as_one(checkout))
        .collect();
    // An unkept step reads what no list names.
    let Some(specs) = specs else {
        return Vec::new();
    };
    tracked
        .into_iter()
        .filter(|path| !under(path, "app") && !specs.iter().any(|spec| spec.reads(path)))
        .collect()
}

#[cfg(test)]
mod laws;
