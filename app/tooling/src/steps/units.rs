//! The units of a unit step: each with the paths it does not read. A crate reads its own and its
//! dependencies' directories; a test file reads what its imports reach; a scene also skips the
//! app's dynamically loaded chunks until it fetched them. Any failure runs the step whole.

use super::spec::under;
use super::table::{self, CRATE_READS, SCENE_LATER, UNIT_SCOPES};
use super::{Shared, TestDir, Units, units_base};
use crate::{Error, process};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

/// A unit, and the words of the paths it does not read: `!<path>` is read though a skip holds it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Unit {
    pub name: String,
    pub skips: Vec<String>,
}

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    manifest_path: PathBuf,
    dependencies: Vec<Dependency>,
}

#[derive(Deserialize)]
struct Dependency {
    path: Option<PathBuf>,
}

/// esbuild's metafile: each input and the bundles it made, by path.
#[derive(Deserialize)]
struct Metafile {
    inputs: BTreeMap<String, Imports>,
    #[serde(default)]
    outputs: BTreeMap<String, Bundle>,
}

#[derive(Deserialize)]
struct Imports {
    imports: Vec<Import>,
}

#[derive(Deserialize)]
struct Import {
    path: String,
    kind: String,
    #[serde(default)]
    external: bool,
}

#[derive(Deserialize)]
struct Bundle {
    imports: Vec<Import>,
    inputs: BTreeMap<String, serde_json::Value>,
}

/// What no checkout holds before web-inputs, external to the graph: the generated wire, so a unit
/// that imports it reads all of `web/src/wire`, and the framework's runtime, read whole.
const GENERATED: &[(&str, &str)] = &[
    ("web/src/wire/generated", "web/src/wire"),
    ("web/src/prosopon", "web/src/prosopon"),
];

/// The externals of every bundle the planner makes: the generated sources and the modules.
const EXTERNAL: &[&str] = &[
    "--external:*/generated/wire",
    "--external:*/generated/payload",
    "--external:*/generated/pages",
    "--external:*/generated/viewtree",
    "--external:*/generated/components",
    "--external:./prosopon/*",
    "--external:../prosopon/*",
    "--external:../src/prosopon/*",
    "--external:./prodrome.js",
    "--external:./typeset.js",
];

fn parse<T: serde::de::DeserializeOwned>(path: &Path) -> Result<T, Error> {
    let bytes = std::fs::read(path).map_err(|source| Error::Io {
        path: path.to_owned(),
        source,
    })?;
    serde_json::from_slice(&bytes).map_err(|e| Error::Malformed(format!("{}: {e}", path.display())))
}

/// The units of `units` in the checkout at `root` whose tree's paths are `tree`, its bundles
/// written under `scratch`.
pub(crate) fn of(
    units: Units,
    root: &Path,
    tree: &[String],
    scratch: &Path,
) -> Result<Vec<Unit>, Error> {
    match units {
        Units::Crates => crates(
            &metadata(root)?,
            root,
            tree,
            &units_base(units),
            CRATE_READS,
        ),
        Units::Files(dir) => {
            let entries = std::fs::read_dir(root.join(dir.dir()))
                .map_err(|source| Error::Io {
                    path: root.join(dir.dir()),
                    source,
                })?
                .filter_map(|e| e.ok().map(|e| e.file_name().to_string_lossy().into_owned()))
                .filter(|name| name.ends_with(".test.ts"))
                .map(|name| format!("{}/{name}", dir.dir()));
            let tests = scratch.join(dir.dir().replace('/', "-"));
            bundle(root, &tests, entries, &["--platform=node"])?;
            let tests: Metafile = parse(&tests.join("meta.json"))?;
            match dir {
                TestDir::Test => files(&tests, root, tree, dir),
                TestDir::E2e => {
                    let (app, fixed) = (scratch.join("app"), scratch.join("static"));
                    bundle(
                        root,
                        &app,
                        ["app=web/src/main.ts".to_owned()],
                        &[
                            "--splitting",
                            "--define:__DEV__=false",
                            "--external:./views.js",
                        ],
                    )?;
                    let fixed_entries = ["boot", "sw", "typst/worker", "stores/worker"]
                        .map(|e| format!("web/src/{e}.ts"));
                    bundle(
                        root,
                        &fixed,
                        fixed_entries,
                        &[
                            "--outbase=web/src",
                            "--define:__DEV__=false",
                            "--define:__PRELOAD__=[]",
                            "--define:__CHUNKS__=[]",
                        ],
                    )?;
                    let mut units = scenes(
                        &tests,
                        &parse(&app.join("meta.json"))?,
                        &parse(&fixed.join("meta.json"))?,
                        root,
                        tree,
                    )?;
                    let unserved = unserved(&metadata(root)?, root, tree)?;
                    for unit in &mut units {
                        unit.skips.extend(unserved.iter().cloned());
                    }
                    Ok(units)
                }
            }
        }
    }
}

fn metadata(root: &Path) -> Result<Vec<u8>, Error> {
    let out = process::out(Command::new("cargo").current_dir(root).args([
        "metadata",
        "--manifest-path",
        "app/Cargo.toml",
        "--no-deps",
        "--format-version",
        "1",
        "--offline",
    ]))?;
    Ok(out.into_bytes())
}

/// What of the workspace a scene's run builds nothing from: what none of [`table::SERVED`] reads.
/// What a member's tests alone read (`CRATE_READS` of the whole `app`) is not the binary's.
fn unserved(metadata: &[u8], root: &Path, tree: &[String]) -> Result<Vec<String>, Error> {
    let declared: Vec<(&str, &str)> = CRATE_READS
        .iter()
        .copied()
        .filter(|(_, path)| *path != "app")
        .collect();
    let units = crates(metadata, root, tree, &[], &declared)?;
    let mut skips: Option<BTreeSet<String>> = None;
    for name in table::SERVED {
        let unit = units
            .iter()
            .find(|u| u.name == *name)
            .ok_or_else(|| Error::Malformed(format!("{name} is no workspace member")))?;
        let own: BTreeSet<String> = unit.skips.iter().cloned().collect();
        skips = Some(match skips {
            Some(all) => all.intersection(&own).cloned().collect(),
            None => own,
        });
    }
    Ok(skips.unwrap_or_default().into_iter().collect())
}

/// esbuild's bundle of `entries`, its metafile `<out>/meta.json`.
fn bundle(
    root: &Path,
    out: &Path,
    entries: impl IntoIterator<Item = String>,
    flags: &[&str],
) -> Result<(), Error> {
    let mut cmd = Command::new("esbuild");
    cmd.current_dir(root)
        .args(entries)
        .args(["--bundle", "--format=esm", "--log-level=error"])
        .args(EXTERNAL)
        .args(flags)
        .arg(format!("--metafile={}", out.join("meta.json").display()))
        .arg(format!("--outdir={}", out.join("bundle").display()));
    process::out(&mut cmd).map(drop)
}

/// One unit per workspace member, reading its own and its transitive dependencies' directories
/// and `declared` paths (`(member, path)`). Every member's `Cargo.toml` is every unit's input:
/// features unify across the workspace.
pub fn crates(
    metadata: &[u8],
    root: &Path,
    tree: &[String],
    base: &[String],
    declared: &[(&str, &str)],
) -> Result<Vec<Unit>, Error> {
    let metadata: Metadata = serde_json::from_slice(metadata)
        .map_err(|e| Error::Malformed(format!("cargo metadata: {e}")))?;
    let relative = |path: &Path| -> Result<String, Error> {
        path.strip_prefix(root)
            .map(|p| p.to_string_lossy().into_owned())
            .map_err(|_| {
                Error::Malformed(format!("{} is outside {}", path.display(), root.display()))
            })
    };
    let mut members: Vec<(&str, String)> = Vec::new();
    for package in &metadata.packages {
        let dir = package.manifest_path.parent().unwrap_or(root);
        members.push((&package.name, relative(dir)?));
    }
    let by_dir: BTreeMap<&str, &str> = members.iter().map(|(n, d)| (d.as_str(), *n)).collect();
    let mut edges: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for package in &metadata.packages {
        let mut deps = Vec::new();
        for path in package
            .dependencies
            .iter()
            .filter_map(|d| d.path.as_deref())
        {
            if let Some(name) = by_dir.get(relative(path)?.as_str()) {
                deps.push(*name);
            }
        }
        edges.insert(&package.name, deps);
    }
    if let Some((name, _)) = declared
        .iter()
        .find(|(name, _)| !members.iter().any(|(m, _)| m == name))
    {
        return Err(Error::Malformed(format!("{name} is no workspace member")));
    }
    Ok(members
        .iter()
        .map(|(name, _)| {
            let closure = reach(name, |n| edges.get(n).cloned().unwrap_or_default());
            let reads: Vec<&str> = members
                .iter()
                .filter(|(n, _)| closure.contains(n))
                .map(|(_, dir)| dir.as_str())
                .chain(
                    declared
                        .iter()
                        .filter(|(n, _)| closure.contains(n))
                        .map(|(_, p)| *p),
                )
                .collect();
            let read = |path: &str| reads.iter().any(|r| under(path, r) || under(r, path));
            let mut skips: Vec<String> = base.iter().filter(|p| !read(p)).cloned().collect();
            for (_, dir) in members.iter().filter(|(_, dir)| !read(dir)) {
                let manifest = format!("{dir}/Cargo.toml");
                let mut tops = BTreeSet::new();
                for path in tree.iter().filter(|p| under(p, dir) && **p != manifest) {
                    let top = path[dir.len() + 1..].split('/').next().unwrap_or_default();
                    if tops.insert(top) {
                        skips.push(format!("{dir}/{top}"));
                    }
                }
            }
            Unit {
                name: (*name).to_owned(),
                skips,
            }
        })
        .collect())
}

/// Every node `next` reaches from `from`, `from` among them.
fn reach<'a>(from: &'a str, next: impl Fn(&'a str) -> Vec<&'a str>) -> BTreeSet<&'a str> {
    let mut seen = BTreeSet::from([from]);
    let mut todo = vec![from];
    while let Some(at) = todo.pop() {
        for n in next(at) {
            if seen.insert(n) {
                todo.push(n);
            }
        }
    }
    seen
}

/// `path` resolved against the directory of `from`, `.` and `..` folded away.
fn joined(from: &str, path: &str) -> String {
    let mut parts: Vec<&str> = from.split('/').collect();
    parts.pop();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    parts.join("/")
}

/// A test file's unit: its name, what its imports reach and the words of what it skips.
struct Reached {
    unit: Unit,
    closure: BTreeSet<String>,
}

/// One unit per test file of `dir`, reading what its imports reach and the paths the directory
/// shares with it. A path the unit's kind skips that the directory shares is carved out as
/// `!<path>`. The generated wire is read by a file that imports it or shares a path above it. An
/// output of web-inputs is read when a file its imports reach names the output's variable.
fn reached(
    meta: &Metafile,
    root: &Path,
    tree: &[String],
    dir: TestDir,
) -> Result<Vec<Reached>, Error> {
    let base = units_base(Units::Files(dir));
    let roots: Vec<&String> = meta
        .inputs
        .keys()
        .filter(|p| {
            p.rsplit_once('/').is_some_and(|(d, _)| d == dir.dir()) && p.ends_with(".test.ts")
        })
        .collect();
    if roots.is_empty() {
        return Err(Error::Malformed(format!("no entry under {}", dir.dir())));
    }
    let imports = |p: &str| -> Vec<&str> {
        meta.inputs.get(p).map_or_else(Vec::new, |i| {
            i.imports
                .iter()
                .filter(|i| meta.inputs.contains_key(&i.path))
                .map(|i| i.path.as_str())
                .collect()
        })
    };
    let names_external = |p: &str, under_dir: &str| {
        meta.inputs.get(p).is_some_and(|i| {
            i.imports
                .iter()
                .any(|i| i.external && under(&joined(p, &i.path), under_dir))
        })
    };
    roots
        .into_iter()
        .map(|test| {
            let closure: BTreeSet<String> = reach(test, imports)
                .into_iter()
                .map(str::to_owned)
                .collect();
            if let Some(skipped) = closure.iter().find(|p| base.iter().any(|b| under(p, b))) {
                return Err(Error::Malformed(format!(
                    "{test} imports {skipped}, which every unit skips"
                )));
            }
            let own: Vec<&str> = table::shared(dir)
                .iter()
                .filter_map(|s| match s {
                    Shared::Every(path) => Some(*path),
                    Shared::One(file, path) => (file == test).then_some(*path),
                })
                .collect();
            let generated = GENERATED
                .iter()
                .filter(|(dir, _)| closure.iter().any(|p| names_external(p, dir)));
            let reads: Vec<&str> = closure
                .iter()
                .map(String::as_str)
                .chain(own.iter().copied())
                .chain(generated.map(|(_, reads)| *reads))
                .collect();
            let read = |p: &str| reads.iter().any(|r| under(p, r));
            let text: Vec<String> = closure
                .iter()
                .map(|p| std::fs::read_to_string(root.join(p)).unwrap_or_default())
                .collect();
            let outputs = GENERATED
                .iter()
                .filter(|(dir, _)| !reads.iter().any(|r| under(dir, r)))
                .map(|(dir, _)| *dir)
                .chain(
                    table::loads(dir)
                        .iter()
                        .filter(|o| !read(o.entry) && !text.iter().any(|t| t.contains(o.var)))
                        .map(|o| o.entry),
                );
            let carved = own
                .iter()
                .filter(|p| base.iter().any(|b| under(p, b)))
                .map(|p| format!("!{p}"));
            let scoped = tree
                .iter()
                .filter(|p| UNIT_SCOPES.iter().any(|s| under(p, s)) && !read(p));
            let skips = base
                .iter()
                .cloned()
                .chain(carved)
                .chain(outputs.map(str::to_owned))
                .chain(scoped.cloned())
                .collect();
            Ok(Reached {
                unit: Unit {
                    name: test.clone(),
                    skips,
                },
                closure,
            })
        })
        .collect()
}

fn files(meta: &Metafile, root: &Path, tree: &[String], dir: TestDir) -> Result<Vec<Unit>, Error> {
    Ok(reached(meta, root, tree, dir)?
        .into_iter()
        .map(|r| r.unit)
        .collect())
}

/// As `files`, each scene also skipping the app's dynamically loaded chunks and the outputs it
/// loads only later, but what the always-loaded bundles (`fixed`) read: a page runs such a chunk
/// only once it fetched it, which `narrow` names.
fn scenes(
    meta: &Metafile,
    app: &Metafile,
    fixed: &Metafile,
    root: &Path,
    tree: &[String],
) -> Result<Vec<Unit>, Error> {
    let main = app
        .outputs
        .keys()
        .find(|p| *p == "app.js" || p.ends_with("/app.js"))
        .ok_or_else(|| Error::Malformed("no app.js among the app's outputs".into()))?;
    let loaded = reach(main, |at| {
        app.outputs.get(at).map_or_else(Vec::new, |out| {
            out.imports
                .iter()
                .filter(|i| i.kind == "import-statement" && app.outputs.contains_key(&i.path))
                .map(|i| i.path.as_str())
                .collect()
        })
    });
    let later: Vec<&str> = SCENE_LATER.iter().map(|o| o.entry).collect();
    let dynamic: Vec<&str> = app
        .outputs
        .iter()
        .filter(|(path, _)| {
            Path::new(path).extension().is_some_and(|e| e == "js")
                && !loaded.contains(path.as_str())
        })
        .flat_map(|(_, out)| out.inputs.keys().map(String::as_str))
        .filter(|path| !fixed.inputs.contains_key(*path))
        .chain(later.iter().copied())
        .collect();
    let fetched: Vec<&String> = tree
        .iter()
        .filter(|p| dynamic.iter().any(|d| under(p, d)))
        .collect();
    let virtual_: Vec<&str> = later
        .iter()
        .copied()
        .filter(|l| !tree.iter().any(|p| under(p, l)))
        .collect();
    Ok(reached(meta, root, tree, TestDir::E2e)?
        .into_iter()
        .map(|Reached { unit, closure }| {
            let mut seen = BTreeSet::new();
            let skips = unit
                .skips
                .into_iter()
                .chain(virtual_.iter().map(|v| (*v).to_owned()))
                .chain(
                    fetched
                        .iter()
                        .filter(|p| !closure.contains(**p))
                        .map(|p| (*p).clone()),
                )
                .filter(|s| seen.insert(s.clone()))
                .collect();
            Unit {
                name: unit.name,
                skips,
            }
        })
        .collect())
}

/// The skips a scene keeps once it fetched the paths `reads` names.
pub(crate) fn narrow(skips: &[String], reads: &[String]) -> Vec<String> {
    skips
        .iter()
        .filter(|s| !reads.iter().any(|r| under(s, r)))
        .cloned()
        .collect()
}
