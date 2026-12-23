//! The search call over a script standing in for `claude`: what it is given and what is read of
//! its answer. No model is asked.

use std::path::Path;

use suzatary_io_model::model::search::{Hit, Searcher};
use suzatary_io_model::model::{ClaudeCli, Fence};
use suzatary_services::web::SearchQuery;

/// A search whose `claude` keeps its arguments and stdin in `heard` and prints `lines`.
fn over(dir: &Path, lines: &[serde_json::Value]) -> Searcher {
    let answer = dir.join("answer");
    let printed: Vec<String> = lines.iter().map(ToString::to_string).collect();
    std::fs::write(&answer, printed.join("\n")).expect("the answer");
    let script = suzatary_testkit::fake_program(
        dir,
        "claude",
        &format!(
            "#!/bin/sh\nprintf '%s\\n' \"$@\" > {heard}\ncat >> {heard}\ncat {}\n",
            answer.display(),
            heard = dir.join("heard").display()
        ),
    );
    Searcher::new(
        ClaudeCli::new("a-model", Fence::at("/nonexistent/fence.json"))
            .with_binary(script.display().to_string()),
    )
}

fn answered(results: &serde_json::Value) -> serde_json::Value {
    serde_json::json!({
        "type": "user",
        "tool_use_result": { "query": "tenancy deposit rules", "results": results },
    })
}

/// The model's own last word, which names a page no search found.
fn done() -> serde_json::Value {
    serde_json::json!({
        "type": "result",
        "subtype": "success",
        "is_error": false,
        "num_turns": 2,
        "duration_ms": 5,
        "session_id": "00000000-0000-4000-8000-000000000001",
        "result": "See https://invented.example.test/",
    })
}

fn query() -> SearchQuery {
    SearchQuery::try_from("tenancy deposit rules".to_owned()).expect("a query")
}

#[test]
fn a_search_is_given_the_query_and_the_search_tool_alone_and_answers_what_the_tool_found() {
    let dir = suzatary_testkit::scratch("search-found");
    let found = answered(&serde_json::json!([
        { "tool_use_id": "one", "content": [
            { "title": "Deposits", "url": "https://rules.example.test/deposits" }
        ]},
        "Here is what I found.",
    ]));
    let hits = over(dir.path(), &[found, done()]).search(&query());
    assert_eq!(
        hits.expect("a search that ran"),
        [Hit {
            title: "Deposits".to_owned(),
            url: "https://rules.example.test/deposits".to_owned(),
        }]
    );

    let heard = std::fs::read_to_string(dir.path().join("heard")).expect("what it heard");
    assert!(
        heard.contains("--tools\nWebSearch\n--allowedTools\nWebSearch\n"),
        "{heard}"
    );
    assert!(
        heard.contains("--strict-mcp-config\n--setting-sources\n\n"),
        "{heard}"
    );
    assert!(heard.ends_with("\n\ntenancy deposit rules"), "{heard}");
}

#[test]
fn a_search_that_did_not_run_is_a_failure_with_the_reason_and_never_the_models_words() {
    let dir = suzatary_testkit::scratch("search-failed");
    let said = answered(&serde_json::json!(["Web search error: unavailable"]));
    let failed = over(dir.path(), &[said, done()]).search(&query());
    let reason = failed.expect_err("no page came").to_string();
    assert!(reason.contains("Web search error: unavailable"), "{reason}");

    let unused = over(dir.path(), &[done()]).search(&query());
    let reason = unused.expect_err("no search ran").to_string();
    assert!(reason.contains("the model ran no search"), "{reason}");
}
