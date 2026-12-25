//! `suzatary measure` through the real binary: recorded GitHub answers served from this machine
//! and a fixture deploy log in, the reason it writes out for each source and the rows it leaves.

use std::io::Write as _;
use std::path::Path;
use std::process::Output;
use std::sync::{Arc, Mutex};

use chrono::{Duration, SecondsFormat, Utc};
use serde_json::{Value, json};
use suzatary_plan::measured::DRAFT_RUN;

use super::todos::{a_chain, an_instance, scratch};
use crate::common::fake_http::{read, respond};

/// `hours` before now, as GitHub and the logs spell an instant.
fn ago(hours: i64) -> String {
    (Utc::now() - Duration::hours(hours)).to_rfc3339_opts(SecondsFormat::Secs, true)
}

fn commit(sha: &str, parents: &[&str], hours: i64) -> Value {
    let parents: Vec<Value> = parents.iter().map(|sha| json!({ "sha": sha })).collect();
    json!({"sha": sha, "parents": parents, "commit": {"author": {"date": ago(hours)}}})
}

/// One gate run that started `hours` before now and ended `minutes` later.
fn run(id: u64, sha: &str, event: &str, conclusion: &str, hours: i64, minutes: i64) -> Value {
    let started = Utc::now() - Duration::hours(hours);
    let at = |at: chrono::DateTime<Utc>| at.to_rfc3339_opts(SecondsFormat::Secs, true);
    json!({
        "id": id, "head_sha": sha, "event": event, "conclusion": conclusion, "run_attempt": 1,
        "display_title": "whole gate: A change",
        "created_at": at(started), "updated_at": at(started + Duration::minutes(minutes)),
    })
}

/// The listings of `example/lib`, each by its path. Pull request 1 merged one commit with no
/// comment; pull request 2 answered a marked comment with a second commit.
fn listings() -> Vec<(&'static str, String)> {
    let pull = |number: u64, merged: i64, sha: &str| {
        json!({"number": number, "merged_at": ago(merged), "merge_commit_sha": sha,
               "updated_at": ago(merged)})
    };
    let commits = [
        commit("one", &["two", "b1"], 2),
        commit("b1", &["two"], 5),
        commit("two", &["base", "b3"], 30),
        commit("b3", &["b2"], 31),
        commit("b2", &["base"], 40),
        commit("base", &[], 50),
    ];
    let said = json!([{"issue_url": "https://api.example.test/repos/example/lib/issues/2",
                       "created_at": ago(35), "body": "please rename <!--r-->"}]);
    let mut cured = run(2, "b", "pull_request", "success", 29, 40);
    cured["run_attempt"] = json!(2);
    // A draft's green before the red on the same head, and a draft's red on a head of its own.
    let draft = |mut run: Value| {
        run["display_title"] = json!(format!("{DRAFT_RUN}A change"));
        run
    };
    let runs = json!({"workflow_runs": [
        draft(run(6, "c", "pull_request", "success", 29, 3)),
        draft(run(7, "f", "pull_request", "failure", 27, 3)),
        run(1, "a", "pull_request", "success", 30, 10),
        cured,
        run(3, "c", "pull_request", "failure", 28, 5),
        run(4, "d", "schedule", "success", 50, 30),
        run(5, "e", "schedule", "success", 80, 30),
    ]});
    vec![
        (
            "/repos/example/lib/pulls",
            json!([pull(1, 2, "one"), pull(2, 30, "two")]).to_string(),
        ),
        ("/repos/example/lib/commits", json!(commits).to_string()),
        ("/repos/example/lib/issues/comments", said.to_string()),
        (
            "/repos/example/lib/actions/workflows/gate.yml/runs",
            runs.to_string(),
        ),
    ]
}

/// A server of the listings, 404 for any other path; its address and the paths it was asked.
fn serving() -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let address = listener.local_addr().expect("an address");
    let asked = Arc::new(Mutex::new(Vec::new()));
    let seen = Arc::clone(&asked);
    let listings = listings();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let Ok(request) = read(&stream) else { continue };
            let (status, body) = listings
                .iter()
                .find(|(path, _)| *path == request.path)
                .map_or((404, "{}"), |(_, body)| (200, body.as_str()));
            seen.lock().expect("the paths").push(request.path);
            respond(stream, status, &[], body);
        }
    });
    (format!("http://{address}"), asked)
}

fn suzatary(instance: &Path, api: &str, args: &[&str]) -> Output {
    crate::binary::keyed_dev()
        .env("SUZATARY_GITHUB_API", api)
        .arg("--instance")
        .arg(instance)
        .args(args)
        .output()
        .expect("the binary runs")
}

fn succeeds(instance: &Path, api: &str, args: &[&str]) -> String {
    let output = suzatary(instance, api, args);
    assert!(
        output.status.success(),
        "{args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).into_owned()
}

/// Each situation, the source and fields that measure it, and what the run says of it.
const CASES: [(&str, &str, &str, &str); 9] = [
    ("perday", "github.merged_per_day", "", "measured: 0.20"),
    (
        "firstcommit",
        "github.first_commit_to_merge",
        "",
        "measured: 6.50",
    ),
    (
        "live",
        "deploy.merge_to_live",
        "deploy_log = \"LOG\"",
        "measured: 2.00",
    ),
    (
        "sendback",
        "github.no_send_back",
        "marker = \"<!--r-->\"",
        "measured: 0.50",
    ),
    (
        "quick",
        "github.gates_within_20m",
        "workflow = \"gate.yml\"",
        "measured: 0.50",
    ),
    (
        "nights",
        "github.green_nights",
        "workflow = \"gate.yml\"",
        "measured: 2.00",
    ),
    (
        "reds",
        "github.reds_from_change",
        "workflow = \"gate.yml\"",
        "measured: 0.50",
    ),
    ("moves", "store.moves_come_true", "", "not set, no move"),
    (
        "gone",
        "github.green_nights",
        "workflow = \"gone.yml\"",
        "not set, GitHub answered 404",
    ),
];

/// An instance that declares every case over ten days, each situation at 0.4 with its anchors.
fn declared(api: &str) -> std::path::PathBuf {
    let root = scratch("measure");
    a_chain(&root);
    let instance = an_instance(&root);
    let log = root.join("log");
    let lines = format!("{} live 1\n\n{} live 2\n", ago(1), ago(27));
    std::fs::write(&log, lines).expect("a log");
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(&instance)
        .expect("the instance file");
    write!(file, "\n[upkeep]\nchain = \"life\"\n").expect("the upkeep chain");
    for (situation, source, fields, _) in CASES {
        let fields = fields.replace("LOG", &log.display().to_string());
        let repository = if source.starts_with("store.") {
            ""
        } else {
            "repository = \"example/lib\""
        };
        write!(
            file,
            "\n[[measures]]\nstore = \"life\"\nsituation = \"{situation}\"\nwindow_days = 10\n\
             source = \"{source}\"\n{repository}\n{fields}\n"
        )
        .expect("the declaration");
    }
    for (situation, ..) in CASES {
        let add = [
            "situation",
            "add",
            situation,
            "--body",
            "Work lands quickly",
        ];
        let level = [
            "--level",
            "0.5",
            "--actor",
            "ada",
            "--why",
            "not yet measured",
        ];
        succeeds(&instance, api, &[&add[..], &level].concat());
        // `situation add` keeps no reason, so the level is set once for the reason to be kept.
        let set = ["situation", "set", situation, "0.4", "--actor", "ada"];
        let why = ["--why", "not yet measured; anchors 0 = 0.1, 10 = 0.9"];
        succeeds(&instance, api, &[&set[..], &why].concat());
    }
    instance
}

#[test]
fn every_source_is_read_and_each_listing_is_asked_once() {
    let (api, asked) = serving();
    let instance = declared(&api);
    let said = succeeds(&instance, &api, &["measure"]);
    for (situation, _, _, expected) in CASES {
        let line = format!("life/{situation}: {expected}");
        assert!(
            said.lines().any(|said| said.starts_with(&line)),
            "{line}: {said}"
        );
    }
    let show = |id: &str| succeeds(&instance, &api, &["todo", "show", "--json", id]);
    let perday = show("perday");
    assert!(perday.contains(r#""level":"11.60%""#), "{perday}");
    assert!(perday.contains(r#""actor":"measure""#), "{perday}");
    assert!(show("gone").contains(r#""level":"40.00%""#));
    assert!(show("measurelifegone").contains("did not set life/gone"));
    let mut asked = asked.lock().expect("the paths").clone();
    asked.sort();
    let mut once: Vec<String> = listings()
        .iter()
        .map(|(path, _)| (*path).to_owned())
        .collect();
    once.push("/repos/example/lib/actions/workflows/gone.yml/runs".to_owned());
    once.sort();
    assert_eq!(asked, once);
}

#[test]
fn a_field_of_another_source_is_refused() {
    for (source, field) in [
        ("store.moves_come_true", "repository = \"example/lib\""),
        (
            "github.merged_per_day",
            "repository = \"example/lib\"\nworkflow = \"gate.yml\"",
        ),
    ] {
        let root = scratch("measure");
        a_chain(&root);
        let instance = an_instance(&root);
        let mut file = std::fs::OpenOptions::new()
            .append(true)
            .open(&instance)
            .expect("the instance file");
        write!(
            file,
            "\n[[measures]]\nstore = \"life\"\nsituation = \"speed\"\nwindow_days = 10\n\
             source = \"{source}\"\n{field}\n"
        )
        .expect("the declaration");
        let refused = suzatary(&instance, "http://127.0.0.1:1", &["measure"]);
        let why = String::from_utf8_lossy(&refused.stderr);
        assert!(
            !refused.status.success() && why.contains("unknown field"),
            "{why}"
        );
    }
}
