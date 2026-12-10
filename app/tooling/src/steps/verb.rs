//! `train gate-steps`: the step table and its selection as `scripts/merge-gate.sh` reads them.

use super::spec::Spec;
use super::table::{self, STEPS};
use super::{
    Checkout, Choice, Halves, Moved, Reads, Selection, Step, TestDir, Units, WebOutput, affected,
    units_base,
};
use crate::{Error, Half, git};
use clap::{Args, Parser, Subcommand};
use std::fmt::Write as _;
use std::io::{BufRead, Write as _};
use std::path::Path;

#[derive(Parser, Clone, PartialEq, Eq, Debug)]
#[command(name = "gate-steps")]
pub struct Asked {
    #[command(subcommand)]
    act: Act,
}

#[derive(Subcommand, Clone, PartialEq, Eq, Debug)]
enum Act {
    /// Every step: its half, what it reads beside the tree, its lane, its name, its reads (a unit
    /// step's kind, `~` and its reads as one unit) and its command; then the builds gate.yml's
    /// jobs make, the steps kept together, those kept by web-inputs' outputs and the heavy order.
    List,
    /// Each chosen step whose verdict can differ from `<rev>`'s, with the first path it reads that
    /// HEAD changes from `<rev>`, or that it reads beside the tree.
    Affected {
        rev: String,
        #[command(flatten)]
        chosen: Chosen,
    },
    /// The table and the run's choice as the bash arrays the gate runs.
    Declare {
        #[command(flatten)]
        chosen: Chosen,
    },
    /// The lines of a `git ls-tree` on stdin whose path the step reads under `<spec>`.
    ReadBy { step: String, spec: String },
}

#[derive(Args, Clone, PartialEq, Eq, Debug)]
struct Chosen {
    /// The tree half alone.
    #[arg(long, conflicts_with = "only_live")]
    no_live: bool,
    /// The live half alone.
    #[arg(long)]
    only_live: bool,
    /// These steps alone.
    #[arg(long, value_delimiter = ',')]
    steps: Vec<String>,
}

impl Chosen {
    fn selection(self) -> Result<Selection, Error> {
        let halves = match (self.no_live, self.only_live) {
            (true, _) => Halves::One(Half::Tree),
            (_, true) => Halves::One(Half::Live),
            (false, false) => Halves::Both,
        };
        Selection::of(halves, self.steps)
    }
}

impl Asked {
    pub fn parse(words: &[&str]) -> Result<Asked, Error> {
        Asked::try_parse_from(std::iter::once("gate-steps").chain(words.iter().copied()))
            .map_err(|e| Error::Usage(e.to_string()))
    }
}

pub fn run(asked: Asked) -> Result<u8, Error> {
    let text = match asked.act {
        Act::List => list(&Checkout::read(Path::new("."))?),
        Act::Affected { rev, chosen } => {
            let changed = git::out(&[
                "-c",
                "core.quotePath=false",
                "diff",
                "--no-renames",
                "--name-only",
                &rev,
                "HEAD",
            ])?;
            let changed: Vec<String> = changed.lines().map(str::to_owned).collect();
            affected(
                &chosen.selection()?,
                &Checkout::read(Path::new("."))?,
                &changed,
            )
            .into_iter()
            .map(|(name, moved)| match moved {
                Moved::Beside => format!("{name} reads beside the tree\n"),
                Moved::Reads(path) => format!("{name} reads {path}\n"),
            })
            .collect()
        }
        Act::Declare { chosen } => declare(&chosen.selection()?, &Checkout::read(Path::new("."))?),
        Act::ReadBy { step, spec } => read_by(Step::named(&step)?, Spec::parse(&spec)?)?,
    };
    std::io::stdout()
        .write_all(text.as_bytes())
        .map_err(|source| Error::Io {
            path: "stdout".into(),
            source,
        })?;
    Ok(0)
}

fn read_by(step: &Step, spec: Spec) -> Result<String, Error> {
    let spec = step.own(spec);
    let mut out = String::new();
    for line in std::io::stdin().lock().lines() {
        let line = line.map_err(|source| Error::Io {
            path: "stdin".into(),
            source,
        })?;
        if spec.reads(line.rsplit('\t').next().unwrap_or_default()) {
            out.push_str(&line);
            out.push('\n');
        }
    }
    Ok(out)
}

fn beside(step: &Step) -> String {
    if step.beside.is_empty() {
        return "nothing".into();
    }
    step.beside
        .iter()
        .map(|b| b.name())
        .collect::<Vec<_>>()
        .join(",")
}

/// A unit step's kind as `--list` names it.
fn kind(units: Units) -> String {
    match units {
        Units::Crates => "crates".into(),
        Units::Files(dir) => format!("files:{}", dir.dir()),
    }
}

fn list(checkout: &Checkout) -> String {
    let mut out = format!("cli_only {}\n", table::CLI_ONLY.join(","));
    for step in STEPS {
        let whole = step
            .kept_by(checkout)
            .map_or_else(|| "unkept".into(), |spec| spec.words(","));
        let reads = match step.reads {
            Reads::Units(units) => format!("{}~{whole}", kind(units)),
            Reads::Paths(_) | Reads::Loads(_) | Reads::Unkept => whole,
        };
        let _ = writeln!(
            out,
            "{:<7} {:<15} {:<7} {:<16} {:<50} {}",
            step.half.name(),
            beside(step),
            step.lane.name(),
            step.name,
            reads,
            step.command.words().join(" ")
        );
    }
    let outputs = |pick: fn(&WebOutput) -> &'static str| {
        table::WEB_OUTPUTS
            .iter()
            .map(pick)
            .collect::<Vec<_>>()
            .join(" ")
    };
    let _ = writeln!(out, "build app {}", table::APP_BUILD.join(" "));
    let _ = writeln!(out, "build web {}", outputs(|o| o.output));
    let _ = writeln!(out, "build web-dev {}", outputs(|o| o.development));
    for group in table::TOGETHER {
        let _ = writeln!(out, "together {}", group.join(" "));
    }
    let late: Vec<&str> = STEPS
        .iter()
        .filter(|s| s.loads_outputs())
        .map(|s| s.name)
        .collect();
    let _ = writeln!(out, "keyed_by_outputs {}", late.join(" "));
    let _ = writeln!(out, "heavy {}", table::HEAVY.join(" "));
    out
}

/// A word as bash reads it back: single-quoted.
fn quoted(word: &str) -> String {
    format!("'{}'", word.replace('\'', r"'\''"))
}

fn array(name: &str, words: impl IntoIterator<Item = String>) -> String {
    let words: Vec<String> = words.into_iter().map(|w| quoted(&w)).collect();
    format!("{name}=({})\n", words.join(" "))
}

/// An associative array, each value the words joined by spaces.
fn map<K: AsRef<str>>(name: &str, entries: impl IntoIterator<Item = (K, String)>) -> String {
    let entries: Vec<String> = entries
        .into_iter()
        .map(|(key, value)| format!("[{}]={}", quoted(key.as_ref()), quoted(&value)))
        .collect();
    format!("declare -A {name}=({})\n", entries.join(" "))
}

/// An indexed array of the steps' positions that `pick` holds.
fn marks(name: &str, pick: impl Fn(&Step) -> bool) -> String {
    let marked: Vec<String> = STEPS
        .iter()
        .enumerate()
        .filter(|(_, s)| pick(s))
        .map(|(i, _)| format!("[{i}]=1"))
        .collect();
    format!("{name}=({})\n", marked.join(" "))
}

/// The steps' arrays, in the table's order, and the run's choice of them.
fn declare(selection: &Selection, checkout: &Checkout) -> String {
    let column = |f: &dyn Fn(&Step) -> String| STEPS.iter().map(f).collect::<Vec<_>>();
    let mut out = String::new();
    out += &array("s_name", column(&|s| s.name.into()));
    out += &array("s_half", column(&|s| s.half.name().into()));
    out += &array("s_lane", column(&|s| s.lane.name().into()));
    out += &array(
        "s_reads",
        column(&|s| match s.reads {
            Reads::Paths(_) | Reads::Loads(_) => "kept".into(),
            Reads::Units(units) => kind(units),
            Reads::Unkept => "unkept".into(),
        }),
    );
    out += &array(
        "s_whole",
        column(&|s| s.whole(checkout).map(|w| w.words(" ")).unwrap_or_default()),
    );
    out += &array(
        "s_cmd",
        column(&|s| {
            let words: Vec<String> = s.command.words().iter().map(|w| quoted(w)).collect();
            words.join(" ")
        }),
    );
    out += &array(
        "s_group",
        column(&|s| {
            table::TOGETHER
                .iter()
                .find(|g| g.contains(&s.name))
                .map_or(s.name, |g| g[0])
                .into()
        }),
    );
    out += &array(
        "s_skipped",
        column(&|s| match selection.choice(s) {
            Choice::Runs => String::new(),
            Choice::OtherHalf => format!("{} half", s.half.name()),
            Choice::Unnamed => "not named by --steps".into(),
        }),
    );
    out += &marks("s_heavy", |s| table::HEAVY.contains(&s.name));
    out += &marks("s_stops", |s| table::STOPS.contains(&s.name));
    out += &marks("late", Step::loads_outputs);
    let heavy: Vec<String> = table::HEAVY
        .iter()
        .filter_map(|h| STEPS.iter().position(|s| s.name == *h))
        .map(|i| i.to_string())
        .collect();
    let _ = writeln!(out, "heavy_order=({})", heavy.join(" "));
    out += &map(
        "s_half_of",
        STEPS.iter().map(|s| (s.name, s.half.name().into())),
    );
    out + &units()
}

/// What the unit planner (`gate-units.mjs`) and the web steps read: the units' bases and shared
/// paths, the outputs of web-inputs and the live half's web units and scenes.
fn units() -> String {
    let files = [TestDir::Test, TestDir::E2e];
    let mut out = map(
        "unit_base",
        [
            Units::Crates,
            Units::Files(TestDir::Test),
            Units::Files(TestDir::E2e),
        ]
        .map(|u| (kind(u), units_base(u).join(" "))),
    );
    out += &array(
        "crate_reads",
        table::CRATE_READS.iter().map(|(p, r)| format!("{p}={r}")),
    );
    out += &map(
        "unit_scopes",
        files.map(|d| (d.dir(), table::UNIT_SCOPES.join(" "))),
    );
    out += &map(
        "unit_shared",
        files.map(|d| {
            let words: Vec<String> = table::shared(d).iter().map(|s| s.word()).collect();
            (d.dir(), words.join(" "))
        }),
    );
    out += &map(
        "unit_loads",
        files.map(|d| {
            let words: Vec<String> = table::loads(d)
                .iter()
                .map(|o| format!("{}={}", o.entry, o.var))
                .collect();
            (kind(Units::Files(d)), words.join(" "))
        }),
    );
    out += &array(
        "scene_later",
        table::SCENE_LATER.iter().map(|o| o.entry.to_owned()),
    );
    out += &map(
        "output_at",
        table::WEB_OUTPUTS
            .iter()
            .map(|o| (o.var, o.entry.to_owned())),
    );
    let builds = |pick: fn(&WebOutput) -> &'static str| {
        let words: Vec<String> = table::WEB_OUTPUTS
            .iter()
            .map(|o| format!("{}={}", o.var, pick(o)))
            .collect();
        words.join(" ")
    };
    out += &map(
        "web_builds",
        [
            ("optimised", builds(|o| o.output)),
            ("development", builds(|o| o.development)),
        ],
    );
    let _ = writeln!(
        out,
        "observed={} outputs_maker={}",
        kind(Units::Files(TestDir::E2e)),
        table::OUTPUTS_MAKER
    );
    out += &array(
        "live_web_units",
        table::LIVE_WEB_UNITS.iter().map(|u| (*u).to_owned()),
    );
    out + &array(
        "live_scenes",
        table::LIVE_SCENES.iter().map(|u| (*u).to_owned()),
    )
}
