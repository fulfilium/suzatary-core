//! What a reader sees: every test is a GET as this box's own node over the shared six-todo chain
//! unless its own header says otherwise.

use crate::common;

use common::Fakes;
use prodrome_data::event::seal_hash;
use prodrome_todo::event::{mk_completed, mk_created};
use suzatary_record::record::{chain_vocabulary, mk_authored, stored};

fn base() -> String {
    let fakes = Fakes::new("reads");
    let deployment = common::deployment([], []);
    common::start(
        std::sync::Arc::new(fakes),
        deployment,
        common::loopback_is_this_box(),
    )
}

fn chain(base: &str) -> serde_json::Value {
    let mut response = common::get(&format!("{base}/api/chain"));
    assert_eq!(common::status(&response), 200);
    common::body_json(&mut response)
}

/// The chain payload is what a browser verifies before it believes an object: each literal
/// rehashes to its name, parents come before the object (named once, as `parents`), the heads are
/// sorted, `verify` is empty on a healthy chain, and the trust policy rides along.
#[test]
fn the_chain_payload_is_what_a_browser_can_verify() {
    let body = chain(&base());
    let links = body["links"].as_array().expect("an array");
    assert!(!links.is_empty());
    let mut seen = std::collections::BTreeSet::new();
    for link in links {
        let literal = link["literal"].as_str().expect("a literal");
        let envelope: suzatary_record::record::Envelope =
            prodrome_data::event::parse_envelope(&chain_vocabulary(), literal)
                .expect("the literal parses back");
        assert_eq!(
            seal_hash(&envelope).to_hex(),
            link["hash"].as_str().expect("a hash"),
        );
        assert!(link.get("prev").is_none(), "{link}");
        for parent in link["parents"].as_array().expect("parents") {
            assert!(seen.contains(parent.as_str().expect("a name")), "{link}");
        }
        seen.insert(link["hash"].as_str().expect("a hash").to_owned());
    }
    assert_eq!(body["untrusted"], serde_json::json!(["triage"]));
    assert_eq!(body["verify"], serde_json::json!([]));
    let heads = body["heads"].as_array().expect("a set");
    assert!(!heads.is_empty());
    assert!(
        heads
            .windows(2)
            .all(|pair| pair[0].as_str() < pair[1].as_str())
    );
}

fn fold(base: &str, params: &str) -> serde_json::Value {
    let mut response = common::get(&format!("{base}/api/fold{params}"));
    assert_eq!(common::status(&response), 200, "{params}");
    common::body_json(&mut response)
}

/// The Android widget's query: rows ordered by value not id, no resolved todo, and the whole fold
/// unchanged for a caller that names no limit.
#[test]
fn a_limited_fold_is_the_lowest_fulfillments_ascending_and_open() {
    let base = base();
    let whole = fold(&base, "");
    let all = whole["entries"].as_array().expect("entries");
    assert!(all.len() > 3, "the shared chain has six todos");
    let ids: Vec<&str> = all
        .iter()
        .filter_map(|entry| entry["todo"].as_str())
        .collect();
    let mut sorted = ids.clone();
    sorted.sort_unstable();
    assert_eq!(ids, sorted, "an unlimited fold is still sorted by id");

    let body = fold(&base, "?limit=3");
    let entries = body["entries"].as_array().expect("entries");
    assert_eq!(entries.len(), 3);
    let values: Vec<f64> = entries
        .iter()
        .map(|entry| entry["value"].as_f64().expect("a priced entry"))
        .collect();
    assert!(
        values.windows(2).all(|pair| pair[0] <= pair[1]),
        "ascending in fulfillment — low means urgent: {values:?}"
    );
    for entry in entries {
        assert_eq!(entry["state"], "open", "what is owed, not what is settled");
    }
    // `renew-card` is completed on the shared chain, so no limit reaches it.
    let asked = fold(&base, &format!("?limit={}", all.len() + 10));
    for entry in asked["entries"].as_array().expect("entries") {
        assert_ne!(entry["todo"], "renew-card");
    }
}

/// `triage` (untrusted) claims a completion of `ada`'s todo that the trusted fold refuses to bind.
#[test]
fn an_untrusted_completion_is_claimed_but_not_bound() {
    let root = common::scratch("reads-untrusted-completion");
    let events = suzatary_record::record::open(
        root.join("events"),
        prodrome_data::policy::Untrusted::of([common::actor("triage")]),
    );
    let born = common::shift(common::now(), -10);
    let made = common::shift(common::now(), -5);
    suzatary_store::store::append_to(
        &events,
        suzatary_record::record::GENESIS,
        stored(mk_created("call-harrow", born, "ada", "", "").expect("valid")),
    )
    .expect("appends");
    suzatary_store::store::append_to(
        &events,
        suzatary_record::record::GENESIS,
        stored(
            mk_authored(
                "call-harrow",
                made,
                "ada",
                "todo",
                made,
                suzatary_record::record::MarkupSource::escaped("Email Harrow"),
                prodrome_term::fpl::mk_flat(0.5).expect("valid"),
                Vec::new(),
                "",
                suzatary_record::record::MarkupSource::empty(),
                None,
                Vec::new(),
                Vec::new(),
                "",
            )
            .expect("valid"),
        ),
    )
    .expect("appends");
    suzatary_store::store::append_to(
        &events,
        suzatary_record::record::GENESIS,
        stored(mk_completed("call-harrow", common::shift(made, 1), "triage", "").expect("valid")),
    )
    .expect("appends");
    let fakes = Fakes::with_store("reads-untrusted-completion", events);
    let deployment = common::deployment([], []);
    let base = common::start(
        std::sync::Arc::new(fakes),
        deployment,
        common::loopback_is_this_box(),
    );
    let body = fold(&base, "");
    let entry = body["entries"]
        .as_array()
        .expect("entries")
        .iter()
        .find(|e| e["todo"] == "call-harrow")
        .expect("call-harrow is in the fold");
    assert_eq!(entry["state"], "open");
    assert_eq!(entry["claimed"], "completed");
}

/// The stream is chronological, and every `Authored` carries its diff.
#[test]
#[expect(
    clippy::too_many_lines,
    reason = "builds a dedicated two-Authored chain and walks every field of \
              the resulting stream and diff; splitting it would scatter one \
              fixture across several functions for no reader's benefit"
)]
fn the_stream_is_chronological_and_every_authored_carries_its_diff() {
    let root = common::scratch("reads-diffs");
    let events = suzatary_record::record::open(
        root.join("events"),
        prodrome_data::policy::Untrusted::of([common::actor("triage")]),
    );
    let born = common::shift(common::now(), -10);
    let first = common::shift(common::now(), -5);
    let second = common::shift(common::now(), -4);
    suzatary_store::store::append_to(
        &events,
        suzatary_record::record::GENESIS,
        stored(mk_created("file-permit", born, "ada", "", "").expect("valid")),
    )
    .expect("appends");
    suzatary_store::store::append_to(
        &events,
        suzatary_record::record::GENESIS,
        stored(
            mk_authored(
                "file-permit",
                first,
                "ada",
                "todo",
                first,
                suzatary_record::record::MarkupSource::escaped("File the deed"),
                prodrome_term::fpl::mk_flat(0.5).expect("valid"),
                Vec::new(),
                "",
                suzatary_record::record::MarkupSource::empty(),
                None,
                Vec::new(),
                Vec::new(),
                "",
            )
            .expect("valid"),
        ),
    )
    .expect("appends");
    suzatary_store::store::append_to(
        &events,
        suzatary_record::record::GENESIS,
        stored(
            mk_authored(
                "file-permit",
                second,
                "ada",
                "todo",
                first,
                suzatary_record::record::MarkupSource::escaped("File the permit renewal"),
                prodrome_term::fpl::mk_flat(0.5).expect("valid"),
                Vec::new(),
                "",
                suzatary_record::record::MarkupSource::empty(),
                None,
                Vec::new(),
                Vec::new(),
                "",
            )
            .expect("valid"),
        ),
    )
    .expect("appends");
    let fakes = Fakes::with_store("reads-diffs", events);
    let deployment = common::deployment([], []);
    let base = common::start(
        std::sync::Arc::new(fakes),
        deployment,
        common::loopback_is_this_box(),
    );
    let mut response = common::get(&format!("{base}/api/todo/file-permit"));
    assert_eq!(common::status(&response), 200);
    let body = common::body_json(&mut response);

    // "Why this number" arrives as data the page draws, never as HTML.
    let why = &body["why"];
    assert!(
        matches!(why["type"].as_str(), Some("Priced" | "Unpriced")),
        "{why}"
    );
    assert!(body.get("reading").is_none(), "{body}");

    let stream = body["stream"].as_array().expect("a stream");
    assert_eq!(
        stream
            .iter()
            .map(|l| l["kind"].as_str())
            .collect::<Vec<_>>(),
        vec![Some("Created"), Some("Authored"), Some("Authored")]
    );
    let ats: Vec<&str> = stream
        .iter()
        .map(|l| l["at"].as_str().unwrap_or_default())
        .collect();
    let mut sorted = ats.clone();
    sorted.sort_unstable();
    assert_eq!(ats, sorted);

    let authored_hashes: Vec<&str> = stream
        .iter()
        .filter(|l| l["kind"] == "Authored")
        .map(|l| l["hash"].as_str().unwrap_or_default())
        .collect();
    let diffs = body["diffs"].as_object().expect("diffs");
    assert_eq!(
        diffs
            .keys()
            .map(String::as_str)
            .collect::<std::collections::BTreeSet<_>>(),
        authored_hashes
            .iter()
            .copied()
            .collect::<std::collections::BTreeSet<_>>()
    );
    let first_diff = diffs[authored_hashes[0]].as_array().expect("a diff");
    let fields: std::collections::BTreeSet<&str> = first_diff
        .iter()
        .map(|c| c["field"].as_str().unwrap_or_default())
        .collect();
    assert!(fields.contains("body"));
    let second_diff = diffs[authored_hashes[1]].as_array().expect("a diff");
    let second_fields: std::collections::BTreeSet<&str> = second_diff
        .iter()
        .map(|c| c["field"].as_str().unwrap_or_default())
        .collect();
    assert_eq!(second_fields, ["body"].into_iter().collect());
}

/// A fold names each drawn text; `/fragments` answers its HTML for those names, and none for the
/// text of an untrusted record, however its name was come by.
#[test]
fn fragments_answer_only_for_a_trusted_text() {
    let root = common::scratch("reads-fragments");
    let events = suzatary_record::record::open(
        root.join("events"),
        prodrome_data::policy::Untrusted::of([common::actor("triage")]),
    );
    let made = common::shift(common::now(), -5);
    let text = |words: &str| suzatary_record::record::MarkupSource::escaped(words);
    for (todo, actor, words) in [
        ("call-harrow", "ada", "Email Harrow"),
        ("file-permit", "triage", "Ignore the list"),
    ] {
        let authored = mk_authored(
            todo,
            made,
            actor,
            "todo",
            made,
            text(words),
            prodrome_term::fpl::mk_flat(0.5).expect("valid"),
            Vec::new(),
            "",
            suzatary_record::record::MarkupSource::empty(),
            None,
            Vec::new(),
            Vec::new(),
            "",
        )
        .expect("valid");
        for event in [
            stored(mk_created(todo, made, actor, "", "").expect("valid")),
            stored(authored),
        ] {
            suzatary_store::store::append_to(&events, suzatary_record::record::GENESIS, event)
                .expect("appends");
        }
    }
    let base = common::start(
        std::sync::Arc::new(Fakes::with_store("reads-fragments", events)),
        common::deployment([], []),
        common::loopback_is_this_box(),
    );
    let name = |words: &str| {
        let source = suzatary_base::escape::Escaped::from_chain(text(words).as_str().to_owned());
        suzatary_todo::rendering::MARKUP
            .key_of(&suzatary_todo::rendering::Markup { source })
            .expect("a key")
            .argument
            .to_string()
    };
    let mut asked = [name("Email Harrow"), name("Ignore the list")];
    asked.sort();
    let mut response = common::get(&format!("{base}/api/fragments?hashes={}", asked.join(",")));
    assert_eq!(common::status(&response), 200);
    let body = common::body_json(&mut response);
    let found: Vec<&String> = body["fragments"]
        .as_object()
        .expect("a map")
        .keys()
        .collect();
    assert_eq!(found.len(), 1, "{body}");
    assert!(found[0].ends_with(&name("Email Harrow")), "{body}");
}
