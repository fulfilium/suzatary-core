//! The passes the gate keeps, and the plan they leave a step.
//!
//! A pass is `<dir>/<step>/[<unit>/]<key>`, appended `ok <head> <date>` each time it passes; the
//! outputs maker's pass has its outputs in `<pass>.outputs`, and an observed scene's the paths its
//! tabs fetched in `reads/<key>`. The key is the first 40 hex digits of the SHA-256 of the tree
//! lines the step reads, the environment the steps read, the ignored proptest counterexamples and,
//! for a live step, `data <the stores' digest>`.

use super::spec::Spec;
use super::units::{self, Unit, narrow};
use super::{Checkout, Env, Half, Reads, Step, TestDir, Units};
use crate::instant::Instant;
use crate::{Error, git, process};
use sha2::{Digest, Sha256};
use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};

/// A pass a run of a step keeps when it passes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Pass {
    At(PathBuf),
    /// A scene's, keyed once it says what it fetched.
    Observed {
        unit: String,
        skips: Vec<String>,
    },
}

/// What a running step runs.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Scope {
    Whole,
    /// Whole, since its units could not be read.
    Unread,
    /// Only `run`, of `of` units.
    Units {
        run: Vec<String>,
        of: usize,
    },
}

/// A step's plan: every pass it keeps is kept, or it runs and keeps `keeps` when it passes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Planned {
    Kept { first: PathBuf },
    Runs { scope: Scope, keeps: Vec<Pass> },
}

impl Planned {
    pub(crate) const WHOLE: Planned = Planned::Runs {
        scope: Scope::Whole,
        keeps: Vec::new(),
    };
}

/// Whether this run reads and keeps passes.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Keeping {
    Keeps,
    Not(&'static str),
}

/// Passes are read and kept only in a Nix shell (or for a stub run), at a HEAD whose tree the
/// checkout is: the keys name HEAD's entries, and an untracked file is a difference too.
pub(crate) fn keeping(env: &Env, stub: bool) -> Result<Keeping, Error> {
    let in_shell = env
        .get(OsStr::new("IN_NIX_SHELL"))
        .is_some_and(|v| !v.is_empty());
    if !in_shell && !stub {
        return Ok(Keeping::Not("outside a nix shell"));
    }
    if !git::holds(&["rev-parse", "--verify", "--quiet", "HEAD"])? {
        return Ok(Keeping::Not("no HEAD"));
    }
    let status = git::cmd(&["status", "--porcelain", "--ignore-submodules=none"]).output();
    Ok(
        if status.is_ok_and(|o| o.stdout.is_empty() && o.stderr.is_empty()) {
            Keeping::Keeps
        } else {
            Keeping::Not("the checkout is not HEAD's tree")
        },
    )
}

/// The prefixes of the variables the steps read, each followed by capitals or underscores.
#[rustfmt::skip]
const READ: &[&str] = &[
    "PATH", "SUZATARY_", "CARGO", "RUST", "NODE", "NIX_CFLAGS", "NIX_LDFLAGS", "CC", "CXX", "LD_",
    "LIBRARY_PATH", "PKG_CONFIG", "FONTCONFIG", "TYPST", "TZ", "LANG", "LC_",
];
/// The variables of `SUZATARY_` that name no input: where a run writes, or what keys apart.
#[rustfmt::skip]
const UNREAD: &[&str] = &[
    "INSTANCE", "DATA_TREE", "GATE_UNITS", "GUARD_FULL", "GUARD_PASSES", "GATE_EVIDENCE", "GATE_DATA",
];

/// The lines of `env`'s print that the steps read, sorted bytewise, each ending in a newline.
fn environment(env: &Env) -> Vec<u8> {
    let read = |line: &[u8]| {
        READ.iter().any(|p| {
            line.strip_prefix(p.as_bytes()).is_some_and(|rest| {
                let name = rest
                    .iter()
                    .take_while(|b| b.is_ascii_uppercase() || **b == b'_');
                rest.get(name.count()) == Some(&b'=')
            })
        }) && !UNREAD
            .iter()
            .any(|u| line.starts_with(format!("SUZATARY_{u}=").as_bytes()))
    };
    let mut lines: Vec<Vec<u8>> = Vec::new();
    for (k, v) in env {
        let text = [k.as_bytes(), b"=", v.as_bytes()].concat();
        lines.extend(
            text.split(|b| *b == b'\n')
                .filter(|l| read(l))
                .map(<[u8]>::to_vec),
        );
    }
    lines.sort();
    lines
        .into_iter()
        .flat_map(|l| [l, vec![b'\n']])
        .flatten()
        .collect()
}

/// `sha256sum`'s lines for the ignored proptest counterexamples, which change the cases `test` runs.
fn counterexamples(root: &Path) -> Result<Vec<u8>, Error> {
    let listed = process::output(
        git::cmd(&[
            "ls-files",
            "-z",
            "--others",
            "--ignored",
            "--exclude-standard",
            "--",
            ":(glob)**/proptest-regressions/**",
        ])
        .current_dir(root),
    )?;
    let mut paths: Vec<&[u8]> = listed
        .stdout
        .split(|b| *b == 0)
        .filter(|p| !p.is_empty())
        .collect();
    paths.sort_unstable();
    let mut out = Vec::new();
    for path in paths {
        let file = root.join(OsStr::from_bytes(path));
        let bytes = std::fs::read(&file).map_err(|source| Error::Io { path: file, source })?;
        out.extend(format!("{:x}  ", Sha256::digest(&bytes)).as_bytes());
        out.extend(path);
        out.push(b'\n');
    }
    Ok(out)
}

/// What every key of one run is over (HEAD's tree, its environment, the stores' digest), and
/// where its passes are.
pub(crate) struct Keys {
    pub(crate) head: String,
    pub(crate) tree: String,
    inputs: Vec<u8>,
    data: String,
    pub(crate) dir: PathBuf,
}

impl Keys {
    /// HEAD's tree and the environment the steps read, read once before any step runs.
    pub(crate) fn snapshot(root: &Path, env: &Env, dir: PathBuf) -> Result<Keys, Error> {
        let head = git::out(&["rev-parse", "HEAD"])?;
        let tree =
            process::out(git::cmd(&["ls-tree", "-r", "--full-tree", "HEAD"]).current_dir(root))?;
        let data = env
            .get(OsStr::new("SUZATARY_GATE_DATA"))
            .map_or_else(String::new, |v| v.to_string_lossy().into_owned());
        Ok(Keys {
            head,
            tree: if tree.is_empty() { tree } else { tree + "\n" },
            inputs: [environment(env), counterexamples(root)?].concat(),
            data: format!("data {data}\n"),
            dir,
        })
    }

    /// Where `step`'s pass of `unit` ("" for the whole step) is kept when it reads `spec` of `tree`.
    pub(crate) fn at(&self, step: &Step, unit: &str, tree: &str, spec: Spec) -> PathBuf {
        let spec = step.own(spec);
        let mut hash = Sha256::new();
        for line in tree.lines() {
            if spec.reads(line.rsplit('\t').next().unwrap_or_default()) {
                hash.update(line);
                hash.update("\n");
            }
        }
        hash.update(&self.inputs);
        if step.half == Half::Live {
            hash.update(&self.data);
        }
        let key = format!("{:x}", hash.finalize());
        self.unit_dir(step, unit).join(&key[..40])
    }

    fn unit_dir(&self, step: &Step, unit: &str) -> PathBuf {
        let dir = self.dir.join(step.name);
        if unit.is_empty() {
            dir
        } else {
            dir.join(unit.replace('/', "%"))
        }
    }

    /// The passes a run that passed keeps, each with the file of what its scene fetched; an
    /// observed scene that recorded nothing (another part ran it) keeps none.
    pub(crate) fn made(
        &self,
        step: &Step,
        tree: &str,
        keeps: &[Pass],
        fetched: &Path,
    ) -> Vec<(PathBuf, Option<PathBuf>)> {
        keeps
            .iter()
            .filter_map(|pass| match pass {
                Pass::At(path) => Some((path.clone(), None)),
                Pass::Observed { unit, skips } => {
                    let scene = unit.rsplit('/').next().unwrap_or(unit);
                    let file = fetched.join(scene.strip_suffix(".test.ts").unwrap_or(scene));
                    let reads = lines(&std::fs::read_to_string(&file).ok()?);
                    let spec = Spec::all_but(narrow(skips, &reads));
                    Some((self.at(step, unit, tree, spec), Some(file)))
                }
            })
            .collect()
    }

    /// Each pass `made` written: a line appended, the outputs and the fetched paths beside it.
    pub(crate) fn write(
        &self,
        made: &[(PathBuf, Option<PathBuf>)],
        outputs: &str,
    ) -> Result<(), Error> {
        let io = |path: &Path| {
            let path = path.to_owned();
            move |source| Error::Io { path, source }
        };
        for (file, reads) in made {
            let dir = file.parent().unwrap_or(&self.dir);
            std::fs::create_dir_all(dir).map_err(io(dir))?;
            let line = format!("ok {} {}\n", self.head, Instant::now());
            std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(file)
                .and_then(|mut f| std::io::Write::write_all(&mut f, line.as_bytes()))
                .map_err(io(file))?;
            if !outputs.is_empty() {
                let beside = with_suffix(file, ".outputs");
                std::fs::write(&beside, outputs).map_err(io(&beside))?;
            }
            if let Some(reads) = reads {
                let to = dir.join("reads");
                std::fs::create_dir_all(&to).map_err(io(&to))?;
                let to = to.join(file.file_name().unwrap_or_default());
                std::fs::copy(reads, &to).map_err(io(&to))?;
            }
        }
        Ok(())
    }
}

fn lines(text: &str) -> Vec<String> {
    text.lines()
        .filter(|l| !l.is_empty())
        .map(str::to_owned)
        .collect()
}

pub(crate) fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// Whether a pass is kept at `path`.
fn holds(path: &Path) -> bool {
    std::fs::metadata(path).is_ok_and(|m| m.len() > 0)
}

/// What the passes of one scene were seen to fetch, one of each content.
fn fetched_before(dir: &Path) -> Vec<Vec<String>> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut seen = BTreeSet::new();
    entries
        .filter_map(|e| std::fs::read_to_string(e.ok()?.path()).ok())
        .filter(|text| seen.insert(text.clone()))
        .map(|text| lines(&text))
        .collect()
}

/// Whether a run reads the passes kept so far: `--full` and `--nightly` read none.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Reading {
    Kept,
    Full,
}

/// The planner of one run: the checkout, its keys and where the units' bundles go.
pub(crate) struct Planner<'a> {
    pub(crate) root: &'a Path,
    pub(crate) checkout: &'a Checkout,
    pub(crate) keys: &'a Keys,
    pub(crate) reading: Reading,
    pub(crate) scratch: &'a Path,
}

impl Planner<'_> {
    /// `step`'s plan over `tree` (HEAD's, with web-inputs' outputs for a step that loads them).
    /// A unit step whose units cannot be read runs whole, saying why on stderr; an unkept step
    /// runs whole and keeps nothing.
    pub(crate) fn plan(&self, step: &Step, tree: &str) -> Planned {
        let Some(whole) = step.whole(self.checkout) else {
            return Planned::WHOLE;
        };
        let read = |path: &Path| match self.reading {
            Reading::Kept => holds(path),
            Reading::Full => false,
        };
        let scope = match step.reads {
            Reads::Units(units) => match self.units(step, units, tree) {
                Ok(found) => return self.of_units(step, units, tree, found),
                Err(why) => {
                    eprintln!(
                        "==> {}: its units could not be read, so it runs whole:",
                        step.name
                    );
                    for line in why.to_string().lines().take(20) {
                        eprintln!("    {line}");
                    }
                    Scope::Unread
                }
            },
            Reads::Paths(_) | Reads::Loads(_) | Reads::Unkept => Scope::Whole,
        };
        let at = self.keys.at(step, "", tree, whole);
        if read(&at) {
            Planned::Kept { first: at }
        } else {
            Planned::Runs {
                scope,
                keeps: vec![Pass::At(at)],
            }
        }
    }

    fn units(&self, step: &Step, units: Units, tree: &str) -> Result<Vec<Unit>, Error> {
        let paths: Vec<String> = tree
            .lines()
            .map(|l| l.rsplit('\t').next().unwrap_or_default().to_owned())
            .collect();
        let scratch = self.scratch.join(format!("units-{}", step.name));
        let found = units::of(units, self.root, &paths, &scratch)?;
        if found.is_empty() {
            return Err(Error::Malformed(format!("{} has no unit", step.name)));
        }
        Ok(found)
    }

    /// A scene is kept under any set of paths it was seen to fetch; another unit, by its skips.
    fn of_units(&self, step: &Step, units: Units, tree: &str, found: Vec<Unit>) -> Planned {
        let of = found.len();
        let (mut kept, mut keeps, mut run) = (Vec::new(), Vec::new(), Vec::new());
        for Unit { name, skips } in found {
            let at = match units {
                Units::Files(TestDir::E2e) => match self.reading {
                    Reading::Kept => fetched_before(&self.keys.unit_dir(step, &name).join("reads"))
                        .into_iter()
                        .map(|reads| {
                            let spec = Spec::all_but(narrow(&skips, &reads));
                            self.keys.at(step, &name, tree, spec)
                        })
                        .find(|path| holds(path))
                        .ok_or(Pass::Observed {
                            unit: name.clone(),
                            skips,
                        }),
                    Reading::Full => Err(Pass::Observed {
                        unit: name.clone(),
                        skips,
                    }),
                },
                Units::Crates | Units::Files(TestDir::Test) => {
                    let at = self.keys.at(step, &name, tree, Spec::all_but(skips));
                    match self.reading {
                        Reading::Kept if holds(&at) => Ok(at),
                        Reading::Kept | Reading::Full => Err(Pass::At(at)),
                    }
                }
            };
            match at {
                Ok(at) => kept.push(at),
                Err(pass) => {
                    keeps.push(pass);
                    run.push(name);
                }
            }
        }
        match kept.into_iter().next() {
            Some(first) if keeps.is_empty() => Planned::Kept { first },
            Some(_) | None => Planned::Runs {
                scope: if run.len() < of {
                    Scope::Units { run, of }
                } else {
                    Scope::Whole
                },
                keeps,
            },
        }
    }
}

/// `<head> <date>` of the last line of a kept step's first pass.
pub(crate) fn passed_on(first: &Path) -> String {
    let text = std::fs::read_to_string(first).unwrap_or_default();
    let last = text.lines().last().unwrap_or_default();
    last.split_once(' ').map_or(last, |(_, on)| on).to_owned()
}

/// HEAD's tree with the entries of web-inputs' outputs, for a step that loads them.
pub(crate) fn with_outputs(tree: &str, outputs: &str) -> String {
    let outputs = outputs.trim_end_matches('\n');
    if outputs.is_empty() {
        tree.to_owned()
    } else {
        format!("{tree}{outputs}\n")
    }
}
