//! The tree half on GitHub's runners, for a pull request: `.github/workflows/gate.yml`'s jobs and
//! its `pr-` lanes hold every tree step once, and the live half is one set of steps the box runs.

use super::merge_gate::MADE_AND_READ;
use super::workflows::code;
use super::{Scratch, repo};
use std::collections::{BTreeMap, BTreeSet};
use std::process::Command;
use suzatary_tooling::Half;
use suzatary_tooling::steps::table::STEPS;

/// The names of the half's steps.
fn half(half: Half) -> BTreeSet<String> {
    STEPS
        .iter()
        .filter(|s| s.half == half)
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

/// The step lists the train's tool names, each `pub const <NAME>: &str = "<step>,<step>...";`.
fn train_lists(names: &[&'static str]) -> Vec<(&'static str, Vec<String>)> {
    let train = read("app/tooling/src/gating.rs");
    names
        .iter()
        .copied()
        .map(|name| {
            let steps = train
                .lines()
                .find_map(|line| line.strip_prefix(&format!("pub const {name}: &str = \"")))
                .and_then(|list| list.strip_suffix("\";"))
                .unwrap_or_else(|| panic!("the tool names the box's steps, {name}"))
                .split(',')
                .map(str::to_owned)
                .collect();
            (name, steps)
        })
        .collect()
}

const PR: &str = "pr-";

/// Each step runs in a `pr-` lane or in a job, never both, beside what it reads from another; a step in
/// more than one job is a job's own reader's read or an e2e part.
#[test]
fn gate_yml_and_the_box_run_every_tree_step() {
    let tree = half(Half::Tree);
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

/// `LIVE_EARLY` and `LIVE_AFTER` hold each live step once and nothing else.
#[test]
fn train_runs_every_live_step_once_in_two_runs() {
    let live = half(Half::Live);
    let runs = train_lists(&["LIVE_EARLY", "LIVE_AFTER"]);
    let named: Vec<String> = runs.iter().flat_map(|(_, s)| s.clone()).collect();
    let held: BTreeSet<String> = named.iter().cloned().collect();
    assert_eq!(held, live, "the two runs hold the live steps");
    assert_eq!(named.len(), held.len(), "each once: {named:?}");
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
/// patterns name is drawn twice. A name is the suite prefix `shots: ` that harness.ts adds, then the scene, because node matches the whole name. The scenes are `web/e2e/shots.test.ts`'s `app.scene` calls, counted below.
#[test]
fn gallery_parts_hold_every_scene_once() {
    let patterns: Vec<regex::Regex> = jobs()
        .values()
        .filter_map(|(_, part)| part.strip_prefix("gallery:"))
        .map(|pattern| regex::Regex::new(pattern).expect("a pattern"))
        .collect();
    let mut scenes: Vec<String> = Vec::new();
    for width in ["phone", "middle", "wide"] {
        for theme in ["light", "dark"] {
            scenes.push(format!("shots: {width}, {theme}"));
        }
    }
    for theme in ["light", "dark"] {
        scenes.push(format!("shots: phone cards, {theme}"));
    }
    scenes.push("shots: phone, light, small fixes".to_owned());
    assert_eq!(
        read("web/e2e/shots.test.ts").matches("app.scene(").count(),
        3,
        "a scene call was added or removed: name its scenes above"
    );
    for scene in &scenes {
        let holding = patterns.iter().filter(|p| p.is_match(scene)).count();
        assert_eq!(holding, 1, "{scene:?} runs in {holding} gallery parts");
    }
}

/// gate.yml's `on:`: a train's gate branch, a pull request to master, and the nightly on master.
const GATE_ON: [&str; 8] = [
    "push:",
    "branches: [ 'gate/**' ]",
    "pull_request:",
    "branches: [ master ]",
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

/// A pull request to master and a gate branch alone, never `pull_request_target` (which runs with
/// the base's secrets), a read-only token, a checkout with no credential, no binary cache pushed
/// and the Actions cache restored, never saved.
#[test]
fn gate_yml_runs_on_a_pull_request_and_a_gate_branch_holding_no_secret() {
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

/// In the public repository alone, with no secret, the one token that may write (for the purge),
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
    assert!(store.contains("if: ${{ !github.event.repository.private }}"));
    assert!(!store.contains("secrets."), "no secret");
    assert!(!store.contains("cachix push") && !store.contains("cachix-action"));
    assert!(store.contains("persist-credentials: false"));
    assert_eq!(store.matches(": write").count(), 1, "one permission writes");
    assert!(store.contains("      contents: read\n      actions: write\n"));
    let workflows = std::fs::read_dir(repo().join(".github/workflows")).expect("the workflows");
    for entry in workflows {
        let name = entry.expect("a workflow").file_name();
        let name = name.to_string_lossy();
        if name != "gate-store.yml" && name != "gate-passes.yml" {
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

/// The `if:` of `job` in `body`, folded or not, as the set of its conjuncts; `None` where it is
/// not one `${{ }}` expression or a conjunct holds an `||`, so the set is the whole condition.
fn conjuncts(body: &str, job: &str) -> Option<BTreeSet<String>> {
    let mut lines = body
        .lines()
        .skip_while(|l| l.trim_end() != format!("  {job}:"))
        .skip(1);
    let first = lines.find_map(|l| l.strip_prefix("    if: "))?;
    let text = if first == ">-" {
        let folded: Vec<&str> = lines
            .take_while(|l| l.starts_with("      "))
            .map(str::trim)
            .collect();
        folded.join(" ")
    } else {
        first.to_owned()
    };
    let inner = text.strip_prefix("${{")?.strip_suffix("}}")?;
    inner
        .split("&&")
        .map(|c| (!c.contains("||")).then(|| c.trim().to_owned()))
        .collect()
}

/// A `workflow_run` job holds the repository's token whatever started the run it follows, a
/// fork's or a pull request's too.
#[test]
fn gate_passes_yml_takes_passes_from_this_repositorys_gate_pushes_alone() {
    let passes = code(".github/workflows/gate-passes.yml");
    assert_eq!(
        conjuncts(&passes, "passes"),
        Some(
            [
                "!github.event.repository.private",
                "github.event.workflow_run.event == 'push'",
                "github.event.workflow_run.head_repository.full_name == github.repository",
                "startsWith(github.event.workflow_run.head_branch, 'gate/')",
            ]
            .map(str::to_owned)
            .into()
        ),
        "public, after a push, from this repository, on a gate branch, and nothing looser"
    );
    assert_eq!(
        passes.matches("    if: ").count(),
        1,
        "the job's one condition"
    );
    let loose = "jobs:\n  passes:\n    if: ${{ a && b || c }}\n";
    assert_eq!(
        conjuncts(loose, "passes"),
        None,
        "a disjunction is no set of conjuncts"
    );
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

/// Those whose every job skips in a private repository, and gate.yml's kind, which a push to a
/// `gate/**` branch or a pull request starts.
#[test]
fn core_settings_turns_on_exactly_the_workflows_that_run_in_core() {
    let settings = read("app/tooling/src/core_settings.rs");
    let list = settings
        .split_once("CORE_WORKFLOWS: [&str; 4] = [")
        .and_then(|(_, rest)| rest.split_once("];"))
        .expect("the list CORE_WORKFLOWS");
    let listed: BTreeSet<&str> = list.0.split('"').skip(1).step_by(2).collect();
    let runs_in_core = |body: &str| {
        let jobs: Vec<&str> = body
            .lines()
            .skip_while(|line| *line != "jobs:")
            .filter_map(|line| line.strip_prefix("  ")?.strip_suffix(':'))
            .filter(|name| !name.starts_with(' '))
            .collect();
        trigger(body) == GATE_ON
            || jobs.iter().all(|job| {
                conjuncts(body, job)
                    .is_some_and(|all| all.contains("!github.event.repository.private"))
            })
    };
    let mut in_core = BTreeSet::new();
    for entry in std::fs::read_dir(repo().join(".github/workflows")).expect("the workflows") {
        let name = entry.expect("a workflow").file_name();
        let name = name.to_str().expect("a UTF-8 name").to_owned();
        if runs_in_core(&code(&format!(".github/workflows/{name}"))) {
            in_core.insert(name);
        }
    }
    let in_core: BTreeSet<&str> = in_core.iter().map(String::as_str).collect();
    assert_eq!(
        listed, in_core,
        "CORE_WORKFLOWS in app/tooling/src/core_settings.rs names the workflows that run in core"
    );
    assert!(
        !runs_in_core(
            "on:\n  push:\n    branches: [ master ]\njobs:\n  a:\n    if: ${{ github.event.repository.private }}\n"
        ),
        "a workflow that skips in the public repository is not one"
    );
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
