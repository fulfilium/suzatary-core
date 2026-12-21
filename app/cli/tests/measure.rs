//! `suzatary measure` through the real binary, one test for each source: a recorded GitHub answer
//! served from this machine and a fixture log in, the reason it writes out and the level the
//! chain holds after.

use std::io::Write as _;
use std::path::PathBuf;

use chrono::{Duration, SecondsFormat, Utc};
use serde_json::json;

use super::todos::{a_chain, an_instance, scratch};
use crate::common::fake_http::{read, respond};

/// `hours` before now, as GitHub and the logs spell an instant.
fn ago(hours: i64) -> String {
    (Utc::now() - Duration::hours(hours)).to_rfc3339_opts(SecondsFormat::Secs, true)
}

/// A pull request as GitHub lists it: merged `merged` hours ago when it was, and last updated then.
fn pull(number: u64, merged: Option<i64>) -> serde_json::Value {
    json!({
        "number": number,
        "merged_at": merged.map(ago),
        "updated_at": merged.map_or_else(|| "2020-01-01T00:00:00Z".to_owned(), ago),
    })
}

/// One gate run as GitHub lists it.
fn gate_run(sha: &str, conclusion: &str, hours: i64) -> serde_json::Value {
    json!({"head_sha": sha, "conclusion": conclusion, "created_at": ago(hours)})
}

/// A server of the recorded answers; the address it listens on.
fn serving(pulls: &[serde_json::Value], runs: &[serde_json::Value]) -> String {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
    let address = listener.local_addr().expect("an address");
    let pulls = json!(pulls).to_string();
    let runs = json!({ "workflow_runs": runs }).to_string();
    std::thread::spawn(move || {
        let mut pulls_asked = false;
        for stream in listener.incoming().flatten() {
            let Ok(request) = read(&stream) else { continue };
            let (status, body) = match request.path.rsplit('/').next() {
                // The first page holds the pulls, and the next is empty, as GitHub ends a listing.
                Some("pulls") if std::mem::replace(&mut pulls_asked, true) => (200, "[]"),
                Some("pulls") => (200, pulls.as_str()),
                Some("runs") => (200, runs.as_str()),
                _ => (404, "{}"),
            };
            respond(stream, status, &[], body);
        }
    });
    format!("http://{address}")
}

/// What one run of the verb is given.
struct Case {
    source: &'static str,
    /// The field naming the log this source reads, and the lines of that log.
    log: Option<(&'static str, Vec<String>)>,
    anchors: &'static str,
    pulls: Vec<serde_json::Value>,
    runs: Vec<serde_json::Value>,
}

/// The reason one run writes, and the level the chain then holds.
fn written(case: &Case) -> (String, String) {
    let root = scratch("measure");
    a_chain(&root);
    let instance = an_instance(&root);
    let logs = case
        .log
        .as_ref()
        .map_or_else(String::new, |(field, lines)| {
            let log: PathBuf = root.join("log");
            std::fs::write(&log, lines.join("\n")).expect("a log");
            format!("{field} = \"{}\"\n", log.display())
        });
    let source = case.source;
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(&instance)
        .expect("the instance file");
    write!(
        file,
        "\n[upkeep]\nchain = \"life\"\n\n[[measures]]\nstore = \"life\"\nsituation = \"speed\"\n\
         source = \"{source}\"\nrepository = \"example/lib\"\nwindow_days = 10\n{logs}"
    )
    .expect("the declaration");
    let instance = instance.to_string_lossy();
    let added = crate::binary::keyed_dev()
        .args(["--instance", &instance, "situation", "add", "speed"])
        .args([
            "--body",
            "Work lands quickly",
            "--level",
            "0.5",
            "--actor",
            "ada",
        ])
        .args(["--why", "not yet measured"])
        .output()
        .expect("the binary runs");
    assert!(
        added.status.success(),
        "{}",
        String::from_utf8_lossy(&added.stderr)
    );
    // `situation add` keeps no reason, so the level is set once for the reason to be on the chain.
    let set = crate::binary::keyed_dev()
        .args(["--instance", &instance, "situation", "set", "speed", "0.4"])
        .args(["--actor", "ada"])
        .args(["--why", &format!("not yet measured; {}", case.anchors)])
        .output()
        .expect("the binary runs");
    assert!(
        set.status.success(),
        "{}",
        String::from_utf8_lossy(&set.stderr)
    );
    let api = serving(&case.pulls, &case.runs);
    let measured = crate::binary::keyed_dev()
        .env("SUZATARY_MEASURE_TOKEN", "a-token")
        .env("SUZATARY_GITHUB_API", api)
        .args(["--instance", &instance, "measure"])
        .output()
        .expect("the binary runs");
    assert!(
        measured.status.success(),
        "{}",
        String::from_utf8_lossy(&measured.stderr)
    );
    let shown = crate::binary::keyed_dev()
        .args(["--instance", &instance, "todo", "show", "--json", "speed"])
        .output()
        .expect("the binary runs");
    (
        String::from_utf8_lossy(&measured.stdout)
            .lines()
            .find(|line| line.starts_with("life/"))
            .unwrap_or_default()
            .to_owned(),
        String::from_utf8_lossy(&shown.stdout).into_owned(),
    )
}

#[test]
fn merged_pull_requests_a_day() {
    let (said, shown) = written(&Case {
        source: "github.merged_per_day",
        log: None,
        anchors: "anchors 0 = 0.1, 1 = 0.9",
        pulls: vec![
            pull(1, Some(2)),
            pull(2, Some(30)),
            pull(3, Some(50)),
            pull(4, Some(70)),
            pull(5, Some(90)),
            pull(6, None),
        ],
        runs: vec![],
    });
    assert_eq!(
        said,
        "life/speed: measured: 0.50 over 10 days from github.merged_per_day; anchors 0 = 0.1, 1 = 0.9"
    );
    assert!(shown.contains(r#""level":"50.00%""#), "{shown}");
    assert!(shown.contains(r#""actor":"measure""#), "{shown}");
}

#[test]
fn hours_from_launch_to_merge() {
    let (said, shown) = written(&Case {
        source: "reviewer.launch_to_merge",
        log: Some((
            "reviewer_log",
            vec![
                format!("{} launch 11", ago(10)),
                format!("{} sendback 11", ago(9)),
                String::new(),
                format!("{} launch 12", ago(20)),
            ],
        )),
        anchors: "anchors 24 = 0.1, 2 = 0.9",
        pulls: vec![pull(11, Some(8)), pull(12, Some(16)), pull(13, None)],
        runs: vec![],
    });
    assert_eq!(
        said,
        "life/speed: measured: 3.00 over 10 days from reviewer.launch_to_merge; anchors 24 = 0.1, 2 = 0.9"
    );
    assert!(shown.contains(r#""level":"86.36%""#), "{shown}");
}

#[test]
fn hours_from_merge_to_live() {
    let (said, shown) = written(&Case {
        source: "deploy.merge_to_live",
        log: Some((
            "deploy_log",
            vec![
                format!("{} live 11", ago(9)),
                format!("{} live 12", ago(17)),
            ],
        )),
        anchors: "anchors 24 = 0.1, 1 = 0.9",
        pulls: vec![pull(11, Some(10)), pull(12, Some(20))],
        runs: vec![],
    });
    assert_eq!(
        said,
        "life/speed: measured: 2.00 over 10 days from deploy.merge_to_live; anchors 24 = 0.1, 1 = 0.9"
    );
    assert!(shown.contains(r#""level":"86.52%""#), "{shown}");
}

#[test]
fn share_of_merges_with_no_send_back() {
    let (said, shown) = written(&Case {
        source: "reviewer.no_send_back",
        log: Some(("reviewer_log", vec![format!("{} sendback 22", ago(7))])),
        anchors: "anchors 0.3 = 0.1, 0.9 = 0.9",
        pulls: vec![
            pull(21, Some(5)),
            pull(22, Some(6)),
            pull(23, Some(7)),
            pull(24, Some(8)),
        ],
        runs: vec![],
    });
    assert_eq!(
        said,
        "life/speed: measured: 0.75 over 10 days from reviewer.no_send_back; anchors 0.3 = 0.1, 0.9 = 0.9"
    );
    assert!(shown.contains(r#""level":"70.00%""#), "{shown}");
}

#[test]
fn share_of_reds_that_stayed_red() {
    let (said, shown) = written(&Case {
        source: "github.reds_from_change",
        log: None,
        anchors: "anchors 0.5 = 0.1, 1 = 0.9",
        pulls: vec![],
        runs: vec![
            gate_run("aaa", "failure", 30),
            gate_run("aaa", "success", 29),
            gate_run("bbb", "failure", 28),
            gate_run("ccc", "failure", 27),
            gate_run("ddd", "success", 26),
        ],
    });
    assert_eq!(
        said,
        "life/speed: measured: 0.67 over 10 days from github.reds_from_change; anchors 0.5 = 0.1, 1 = 0.9"
    );
    assert!(shown.contains(r#""level":"36.67%""#), "{shown}");
}
