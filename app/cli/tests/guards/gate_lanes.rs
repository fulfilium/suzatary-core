//! The tree half on GitHub's runners, for a pull request: `.github/workflows/gate.yml`'s jobs and
//! its `pr-` lanes hold every tree step once.

use super::merge_gate::MADE_AND_READ;
use super::workflows::code;
use super::{Scratch, repo};
use std::collections::{BTreeMap, BTreeSet};
use std::process::Command;
use suzatary_plan::measured::DRAFT_RUN;
use suzatary_tooling::Half;
use suzatary_tooling::core_settings::CORE_WORKFLOWS;
use suzatary_tooling::steps::table::STEPS;

fn tree_steps() -> BTreeSet<String> {
    STEPS
        .iter()
        .filter(|s| s.half == Half::Tree)
        .map(|s| s.name.to_owned())
        .collect()
}

fn read(rel: &str) -> String {
    std::fs::read_to_string(repo().join(rel)).unwrap_or_else(|e| panic!("{rel}: {e}"))
}

/// The value of `<key>: '<value>'` (or unquoted, up to a comma or brace) in a flow mapping line.
fn field<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    let rest = line.split_once(&format!("{key}: "))?.1;
    Some(match rest.strip_prefix('\'') {
        Some(quoted) => quoted.split_once('\'')?.0,
        None => rest.split([',', '}']).next()?.trim(),
    })
}

/// By lane: each one's steps and its e2e part.
fn jobs() -> BTreeMap<String, (Vec<String>, String)> {
    read(".github/workflows/gate.yml")
        .lines()
        .filter(|line| line.trim_start().starts_with("- { lane: "))
        .map(|line| {
            let lane = field(line, "lane").expect("a lane").to_owned();
            let steps = field(line, "steps")
                .expect("its steps")
                .split(',')
                .map(str::to_owned)
                .collect();
            let part = field(line, "part").expect("its part").to_owned();
            (lane, (steps, part))
        })
        .collect()
}

const PR: &str = "pr-";

/// Each step runs in a `pr-` lane or in a job, never both, beside what it reads from another; a step in
/// more than one job is a job's own reader's read or an e2e part.
#[test]
fn gate_yml_and_the_box_run_every_tree_step() {
    let tree = tree_steps();
    let (pr, jobs): (BTreeMap<_, _>, BTreeMap<_, _>) = jobs()
        .into_iter()
        .partition(|(lane, _)| lane.starts_with(PR));
    assert!(!jobs.is_empty(), "gate.yml names its jobs");
    let in_pr: Vec<String> = pr.values().flat_map(|(s, _)| s.clone()).collect();
    let on_box: BTreeSet<String> = in_pr.iter().cloned().collect();
    assert_eq!(
        on_box.len(),
        in_pr.len(),
        "a pull request runs each box step once"
    );
    let in_jobs: BTreeSet<String> = jobs.values().flat_map(|(s, _)| s.clone()).collect();
    for name in on_box.iter().chain(&in_jobs) {
        assert!(tree.contains(name), "{name} is no step of the tree half");
    }
    assert_eq!(
        on_box.union(&in_jobs).cloned().collect::<BTreeSet<_>>(),
        tree,
        "the box and the jobs run every step of the tree half"
    );
    assert_eq!(
        on_box.intersection(&in_jobs).count(),
        0,
        "no step runs both on the box and in a job"
    );
    let places = jobs
        .iter()
        .chain(&pr)
        .map(|(lane, (s, _))| (lane.as_str(), s.clone()));
    for (place, held) in places {
        for &(made, reader) in MADE_AND_READ {
            assert!(
                !held.iter().any(|s| s == reader) || held.iter().any(|s| s == made),
                "{place} runs {reader}, which reads what {made} makes, so it runs {made} too"
            );
        }
    }
    for name in &in_jobs {
        let holding: Vec<&str> = jobs
            .iter()
            .filter(|(_, (s, _))| s.contains(name))
            .map(|(lane, _)| lane.as_str())
            .collect();
        let read_there = |lane: &str| {
            MADE_AND_READ
                .iter()
                .any(|&(made, reader)| made == name && jobs[lane].0.iter().any(|s| s == reader))
        };
        let unread: Vec<&&str> = holding.iter().filter(|lane| !read_there(lane)).collect();
        assert!(
            unread.len() <= 1 || unread.iter().all(|lane| !jobs[**lane].1.is_empty()),
            "{name} runs in {holding:?}, more than once for itself and not in parts"
        );
    }
}

/// The journeys' part, the gallery's parts, the parts 1/n to n/n of one n and `timed:1/m` to `timed:m/m`
/// of one m, and only they run e2e.
#[test]
fn gate_yml_e2e_jobs_are_every_part_once() {
    let jobs = jobs();
    let mut parts: Vec<&str> = jobs
        .values()
        .filter(|(s, _)| s.iter().any(|s| s == "e2e"))
        .map(|(_, part)| part.as_str())
        .filter(|part| !part.starts_with("gallery:"))
        .collect();
    parts.sort_unstable();
    let timed: Vec<&str> = parts
        .iter()
        .filter_map(|part| part.strip_prefix("timed:"))
        .collect();
    let numbered: Vec<&str> = parts
        .iter()
        .copied()
        .filter(|part| *part != "journeys" && !part.starts_with("timed:"))
        .collect();
    assert_eq!(
        parts.len(),
        timed.len() + numbered.len() + 1,
        "one journeys part: {parts:?}"
    );
    for cut in [timed, numbered] {
        let n = cut.len();
        assert!(n > 1, "the scenes are split: {parts:?}");
        let want: Vec<String> = (1..=n).map(|k| format!("{k}/{n}")).collect();
        assert_eq!(cut, want, "each part once: {parts:?}");
    }
    assert!(
        jobs.values()
            .all(|(s, part)| s.iter().any(|s| s == "e2e") || part.is_empty()),
        "a part only on an e2e job"
    );
}

/// Each gallery scene runs in exactly one `gallery:` part: a scene no pattern names is never drawn, and one two
/// patterns name is drawn twice. A name is the suite prefix `shots: ` that harness.ts adds, then the scene, because
/// node matches the whole name. The scenes are the rows of `web/e2e/shots.scenes.ts`, which shots.test.ts registers
/// with its one `app.scene` call.
#[test]
fn gallery_parts_hold_every_scene_once() {
    let patterns: Vec<regex::Regex> = jobs()
        .values()
        .filter_map(|(_, part)| part.strip_prefix("gallery:"))
        .map(|pattern| regex::Regex::new(pattern).expect("a pattern"))
        .collect();
    let scenes: Vec<String> = read("web/e2e/shots.scenes.ts")
        .lines()
        .filter_map(|line| line.trim().strip_prefix("{ name: \""))
        .filter_map(|row| row.split_once('"'))
        .map(|(name, _)| format!("shots: {name}"))
        .collect();
    assert!(!scenes.is_empty(), "no row of the gallery was read");
    assert_eq!(
        read("web/e2e/shots.test.ts").matches("app.scene(").count(),
        1,
        "a gallery scene is a row of shots.scenes.ts"
    );
    for scene in &scenes {
        let holding = patterns.iter().filter(|p| p.is_match(scene)).count();
        assert_eq!(holding, 1, "{scene:?} runs in {holding} gallery parts");
    }
}

/// gate.yml's `on:`: a pull request to master, also as it is marked ready, and the nightly on
/// master.
const GATE_ON: [&str; 7] = [
    "pull_request:",
    "branches: [ master ]",
    "types: [ opened, synchronize, reopened, ready_for_review ]",
    "schedule:",
    "- cron: '27 3 * * *'",
    "workflow_dispatch:",
    "",
];

fn trigger(body: &str) -> Vec<&str> {
    body.lines()
        .skip_while(|line| *line != "on:")
        .skip(1)
        .take_while(|line| line.starts_with(' ') || line.is_empty())
        .map(str::trim)
        .collect()
}

/// The values of a `<key>: ` the text spells, each once per spelling.
fn values<'a>(body: &'a str, key: &str) -> BTreeSet<&'a str> {
    body.lines()
        .filter_map(|line| line.trim_start().strip_prefix(key)?.strip_prefix(": "))
        .collect()
}

/// A pull request to master alone, never `pull_request_target` (which runs with
/// the base's secrets), a read-only token, a checkout with no credential, no binary cache pushed
/// and the Actions cache restored, never saved.
#[test]
fn gate_yml_runs_on_a_pull_request_holding_no_secret() {
    let body = code(".github/workflows/gate.yml");
    let on = trigger(&body);
    assert_eq!(on, GATE_ON, "{on:?}");
    assert!(!body.contains("pull_request_target"), "no base-branch run");
    assert!(
        body.contains("permissions:\n  contents: read\n"),
        "the token reads only"
    );
    assert!(!body.contains(": write"), "and no job asks to write");
    assert!(body.contains("persist-credentials: false"));
    assert!(!body.contains("secrets."), "no secret");
    assert!(!body.contains("cachix-action"), "no Cachix action");
    assert!(!body.contains("cachix push"), "no push to the Cachix");
    assert!(body.contains("extra-substituters = https://bmabsout.cachix.org\n"));
    let caches: Vec<&str> = body
        .lines()
        .filter_map(|l| l.split_once("uses: nix-community/cache-nix-action"))
        .map(|(_, rest)| rest)
        .collect();
    assert_eq!(caches.len(), 1, "one use of the cache action: {caches:?}");
    assert!(
        caches[0].starts_with("/restore@"),
        "its restore alone, which has no saving post step: {caches:?}"
    );
    assert!(
        body.contains("continue-on-error: true"),
        "a failed restore is no failure"
    );
}

/// With no secret, the one token that may write (for the purge),
/// the key gate.yml restores, and a failure over half of the repository's 10 GB cache.
#[test]
fn gate_store_yml_saves_the_one_store_on_master() {
    let store = code(".github/workflows/gate-store.yml");
    let gate = code(".github/workflows/gate.yml");
    assert_eq!(
        trigger(&store),
        ["push:", "branches: [master]", ""],
        "a push to master and nothing else"
    );
    assert!(!store.contains("pull_request"));
    assert!(!store.contains("secrets."), "no secret");
    assert!(!store.contains("cachix push") && !store.contains("cachix-action"));
    assert!(store.contains("persist-credentials: false"));
    assert_eq!(store.matches(": write").count(), 1, "one permission writes");
    assert!(store.contains("      contents: read\n      actions: write\n"));
    let workflows = std::fs::read_dir(repo().join(".github/workflows")).expect("the workflows");
    for entry in workflows {
        let name = entry.expect("a workflow").file_name();
        let name = name.to_string_lossy();
        if name != "gate-store.yml" {
            assert!(
                !code(&format!(".github/workflows/{name}")).contains("actions: write"),
                "{name} may not delete the Actions cache"
            );
        }
    }
    let keys = values(&store, "primary-key");
    assert_eq!(keys.len(), 1, "one key: {keys:?}");
    assert_eq!(
        values(&gate, "primary-key"),
        keys,
        "gate.yml restores what this saves"
    );
    let key = keys.first().expect("a key");
    for read in ["flake.nix", "flake.lock", "app/Cargo.lock"] {
        assert!(
            key.contains(&format!("'{read}'")),
            "the key reads {read}: {key}"
        );
    }
    let prefixes = values(&store, "restore-prefixes-first-match");
    assert_eq!(values(&gate, "restore-prefixes-first-match"), prefixes);
    assert_eq!(
        values(&store, "purge-prefixes"),
        prefixes,
        "purges its own entries"
    );
    let prefix = prefixes.first().expect("a prefix");
    assert!(key.starts_with(prefix), "{key} has the prefix {prefix}");
    assert_eq!(values(&store, "purge"), BTreeSet::from(["true"]));
    assert_eq!(values(&store, "purge-created"), BTreeSet::from(["0"]));
    assert_eq!(
        values(&store, "purge-primary-key"),
        BTreeSet::from(["never"])
    );
    let at = |needle: &str| {
        store
            .find(needle)
            .unwrap_or_else(|| panic!("gate-store.yml has {needle:?}"))
    };
    assert!(
        at("nix store gc") < at("cache-nix-action/save@"),
        "collected, then saved"
    );
    assert!(
        at("cache-nix-action/save@") < at("LIMIT: 5000000000"),
        "measured once saved"
    );
    assert!(store.contains("if ((bytes > LIMIT)); then"));
}

/// The `if:` of `job` in `body` as the set of its conjuncts; `None` where it is not one `${{ }}`
/// expression or a conjunct holds an `||`, so the set is the whole condition.
fn conjuncts(body: &str, job: &str) -> Option<BTreeSet<String>> {
    body.lines()
        .skip_while(|l| l.trim_end() != "jobs:")
        .skip_while(|l| l.trim_end() != format!("  {job}:"))
        .skip(1)
        .take_while(|l| job_name(l).is_none())
        .find_map(|l| l.strip_prefix("    if: "))?
        .strip_prefix("${{")?
        .strip_suffix("}}")?
        .split("&&")
        .map(|c| (!c.contains("||")).then(|| c.trim().to_owned()))
        .collect()
}

/// The name a line of `jobs:` gives a job, where it starts one.
fn job_name(line: &str) -> Option<&str> {
    let name = line.strip_prefix("  ")?.strip_suffix(':')?;
    (!name.starts_with(' ')).then_some(name)
}

/// On a draft `gate-quick` runs, with `checks`, `test` and `guards`, and no other job takes a
/// runner; a ready pull request runs them all. The draft's run is marked as the measuring job
/// reads it.
#[test]
fn gate_yml_runs_the_quick_lanes_alone_on_a_draft() {
    let body = code(".github/workflows/gate.yml");
    let jobs = body.split_once("\njobs:\n").expect("jobs").1;
    let on_a_draft: Vec<&str> = (jobs.lines())
        .filter_map(job_name)
        .filter(|job| {
            !conjuncts(&body, job)
                .is_some_and(|all| all.contains("!github.event.pull_request.draft"))
        })
        .collect();
    assert_eq!(on_a_draft, ["gate-quick"]);
    let mark = format!("github.event.pull_request.draft && format('{DRAFT_RUN}{{0}}',");
    // The other pull requests have a prefix too, so no title of theirs starts with the draft's.
    let other = "|| github.event.pull_request && format('whole gate: {0}',";
    let name = body.lines().find(|line| line.starts_with("run-name: "));
    assert!(
        name.is_some_and(|name| name.contains(&mark) && name.contains(other)),
        "{name:?}"
    );
    let lanes: Vec<&str> = (jobs.lines())
        .skip_while(|line| job_name(line) != Some("gate-quick"))
        .skip(1)
        .take_while(|line| job_name(line).is_none())
        .filter_map(|line| field(line, "lane"))
        .collect();
    assert_eq!(lanes, ["checks", "test", "guards"]);
}

/// `scripts/e2e-part.sh <k>/<n>`: the same files on every run, every `timed:` part those that read the
/// page's clock (scripts/web-e2e.sh deals their scenes), `journeys` the journeys' file alone, `gallery:<pattern>` the gallery's alone, and a part that is no part refused.
#[test]
fn e2e_parts_hold_every_file_once() {
    let scratch = Scratch::new("e2e-part");
    let e2e = scratch.join("web/e2e");
    std::fs::create_dir_all(&e2e).expect("web/e2e");
    let files: BTreeSet<String> = (0..11).map(|i| format!("scene{i}")).collect();
    for (i, name) in files.iter().enumerate() {
        std::fs::write(
            e2e.join(format!("{name}.test.ts")),
            "x".repeat(100 + 37 * (i % 5)),
        )
        .expect("a scene");
    }
    std::fs::write(e2e.join("bench.bench.ts"), "not a scene").expect("a bench");
    std::fs::write(
        e2e.join("clock.test.ts"),
        "const ms = performance.now() - start",
    )
    .expect("a timed scene");
    std::fs::write(
        e2e.join("journeys.test.ts"),
        "const ms = performance.now() - start",
    )
    .expect("the journeys");
    std::fs::write(e2e.join("shots.test.ts"), "the gallery").expect("the gallery");
    let part = |arg: &str| {
        let out = Command::new(repo().join("scripts/e2e-part.sh"))
            .arg(arg)
            .current_dir(&*scratch)
            .output()
            .expect("e2e-part.sh runs");
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stdout)
                .lines()
                .map(str::to_owned)
                .collect::<Vec<_>>(),
        )
    };
    for timed in ["timed:1/2", "timed:2/2"] {
        assert_eq!(part(timed), (Some(0), vec!["clock".to_owned()]));
    }
    assert_eq!(part("journeys"), (Some(0), vec!["journeys".to_owned()]));
    assert_eq!(
        part("gallery:^phone"),
        (Some(0), vec!["shots".to_owned()]),
        "the gallery runs in a gallery part alone"
    );
    let mut seen = Vec::new();
    for k in 1..=4 {
        let (code, names) = part(&format!("{k}/4"));
        assert_eq!(code, Some(0));
        assert!(!names.is_empty(), "part {k} holds a file");
        assert_eq!(part(&format!("{k}/4")).1, names, "the same part again");
        seen.extend(names);
    }
    seen.sort();
    assert_eq!(
        seen,
        files.into_iter().collect::<Vec<_>>(),
        "each file once"
    );
    for bad in [
        "5/4",
        "0/4",
        "1",
        "a/b",
        "timed",
        "timed:3/2",
        "timed:0/2",
        "gallery:",
        "",
    ] {
        assert_eq!(part(bad).0, Some(64), "{bad:?} is refused");
    }
}

/// `core-settings` turns every workflow off but the ones it lists, so a renamed file would be
/// turned off by its own rename.
#[test]
fn core_settings_lists_workflows_that_exist() {
    for name in CORE_WORKFLOWS {
        let path = repo().join(".github/workflows").join(name);
        assert!(path.is_file(), "{name} is no workflow of this tree");
    }
}

/// By build job: the steps it runs for, and by lane, the builds it reads (a glob).
fn builds() -> (BTreeMap<String, BTreeSet<String>>, BTreeMap<String, String>) {
    let body = read(".github/workflows/gate.yml");
    let steps = |line: &str| -> BTreeSet<String> {
        field(line, "steps")
            .expect("its steps")
            .split(',')
            .map(str::to_owned)
            .collect()
    };
    let built = body
        .lines()
        .filter(|line| line.trim_start().starts_with("- { build: "))
        .map(|line| {
            (
                field(line, "build").expect("a build").to_owned(),
                steps(line),
            )
        })
        .collect();
    let read = body
        .lines()
        .filter(|line| line.trim_start().starts_with("- { lane: "))
        .map(|line| {
            let lane = field(line, "lane").expect("a lane").to_owned();
            (lane, field(line, "builds").expect("its builds").to_owned())
        })
        .collect();
    (built, read)
}

/// Whether a lane's `builds`, download-artifact's pattern, names the artifact: by itself, or as
/// one alternative of a `{a,b}`.
fn names(pattern: &str, name: &str) -> bool {
    match pattern.split_once('{') {
        Some((head, rest)) => {
            let (alternatives, tail) = rest.split_once('}').expect("a closed brace");
            alternatives
                .split(',')
                .any(|alternative| format!("{head}{alternative}{tail}") == name)
        }
        None => pattern == name,
    }
}

/// A build runs when a lane that reads it may run, so its `steps` are every step of those lanes:
/// with fewer, an affected lane would find no build; with more, a build would run for nothing.
#[test]
fn gate_yml_a_build_runs_for_the_steps_of_its_readers() {
    let (built, read) = builds();
    let lanes = jobs();
    assert_eq!(built.len(), 3, "the web, web-dev and app builds: {built:?}");
    for (build, steps) in &built {
        let name = format!("build-{build}");
        let readers: BTreeSet<String> = read
            .iter()
            .filter(|(_, glob)| names(glob, &name))
            .flat_map(|(lane, _)| lanes[lane].0.clone())
            .collect();
        assert_eq!(
            steps, &readers,
            "{name} runs for the steps of the lanes that read it"
        );
    }
}
