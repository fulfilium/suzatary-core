//! The phone as a replica: `POST /api/objects` driven as a phone drives it, over a real server.

use crate::common;
use common::ada;

use std::sync::Arc;

use common::Fakes;
use prodrome_data::event::{Hash, canonical_envelope, mk_sealed, seal_hash};
use prodrome_todo::event::{mk_completed, mk_created, mk_reopened};
use suzatary_record::record::{Envelope, stored, todo_event};
use suzatary_store::store::Reads as _;

fn guest() -> suzatary_base::capability::Login {
    common::login("guest@example.com")
}

fn writer(tag: &str) -> (String, Arc<Fakes>) {
    let whois = common::FakeWhois::new()
        .naming(common::v4(), ada())
        .naming(common::v6(), guest());
    let fakes = Fakes::new(tag).whois(whois);
    let caps = Arc::new(fakes);
    let deployment = common::deployment([ada(), guest()], [(ada(), common::actor("ada"))]);
    let base = common::start(Arc::clone(&caps), deployment, Vec::new());
    (base, caps)
}

fn events(caps: &Fakes) -> Vec<suzatary_record::record::TodoEvent> {
    caps.chain
        .objects()
        .expect("reads")
        .into_iter()
        .filter_map(|(_, envelope)| todo_event(&envelope).cloned())
        .collect()
}

/// An instant the fixture's clock already believes, so a claim is not future-dated.
fn at(minute: u32) -> prodrome_data::literal::Datetime {
    prodrome_data::literal::Datetime::new(2026, 9, 2, 11, minute, 0, 0).expect("a real instant")
}

fn sealed(prev: Option<&Hash>, event: suzatary_record::record::TodoEvent) -> Envelope {
    mk_sealed(prev.copied(), stored(event))
}

fn signature(object: &Envelope) -> Envelope {
    Envelope::Signed(common::phone().sign(&seal_hash(object)))
}

fn landed(objects: &[&Envelope]) -> serde_json::Value {
    objects
        .iter()
        .flat_map(|object| [seal_hash(object), seal_hash(&signature(object))])
        .map(prodrome_data::event::Hash::to_hex)
        .collect()
}

fn post(base: &str, objects: &[&Envelope]) -> ureq::http::Response<ureq::Body> {
    let literals: Vec<String> = objects
        .iter()
        .flat_map(|o| [canonical_envelope(o), canonical_envelope(&signature(o))])
        .collect();
    common::act(
        &format!("{base}/api/objects"),
        &serde_json::json!({ "objects": literals }),
    )
}

#[test]
fn a_post_from_loopback_is_refused() {
    let whois = common::FakeWhois::new().naming(common::v4(), ada());
    let fakes = Fakes::new("sync-loopback").whois(whois);
    let caps = Arc::new(fakes);
    let deployment = common::deployment([ada()], [(ada(), common::actor("ada"))]);
    let before = events(&caps).len();
    let base = common::start(
        Arc::clone(&caps),
        deployment,
        common::loopback_is_this_box(),
    );
    let object = common::written(
        &caps.chain,
        mk_completed("file-permit", at(8), "ada", "").expect("valid"),
    );
    let mut response = post(&base, &[&object]);
    assert_eq!(common::status(&response), 403);
    assert!(
        common::body_json(&mut response)["error"]
            .as_str()
            .unwrap_or_default()
            .contains("named tailnet peer")
    );
    assert_eq!(events(&caps).len(), before);
}

#[test]
fn a_viewer_who_is_not_an_actor_may_read_but_not_post() {
    if !common::has_ipv6_loopback("a_viewer_who_is_not_an_actor_may_read_but_not_post") {
        return;
    }
    let whois = common::FakeWhois::new()
        .naming(common::v4(), ada())
        .naming(common::v6(), guest());
    let fakes = Fakes::new("sync-guest").whois(whois);
    let caps = Arc::new(fakes);
    let deployment = common::deployment([ada(), guest()], [(ada(), common::actor("ada"))]);
    let base6 = common::Server::new(Arc::clone(&caps), deployment, Vec::new())
        .v6()
        .start()
        .base;
    assert_eq!(
        common::status(&common::get(&format!("{base6}/api/skeleton"))),
        200
    );
    let object = common::written(
        &caps.chain,
        mk_completed("file-permit", at(8), "ada", "").expect("valid"),
    );
    let mut refused = post(&base6, &[&object]);
    assert_eq!(common::status(&refused), 403);
    assert!(
        common::body_json(&mut refused)["error"]
            .as_str()
            .unwrap_or_default()
            .contains("not write")
    );
}

#[test]
fn the_csrf_triple_guards_the_sync_route() {
    let (base, caps) = writer("sync-csrf");
    let object = common::written(
        &caps.chain,
        mk_completed("file-permit", at(8), "ada", "").expect("valid"),
    );
    let body = serde_json::json!({ "objects": [canonical_envelope(&object)] });

    let mut no_header = common::agent()
        .post(format!("{base}/api/objects"))
        .send_json(body.clone())
        .expect("the request completes");
    assert_eq!(common::status(&no_header), 403);
    assert!(
        common::body_json(&mut no_header)["error"]
            .as_str()
            .unwrap_or_default()
            .contains("x-suzatary-act")
    );

    for site in ["cross-site", "same-site", "none"] {
        let mut response = common::agent()
            .post(format!("{base}/api/objects"))
            .header("x-suzatary-act", "1")
            .header("sec-fetch-site", site)
            .send_json(body.clone())
            .expect("the request completes");
        assert_eq!(common::status(&response), 403, "{site}");
        assert!(
            common::body_json(&mut response)["error"]
                .as_str()
                .unwrap_or_default()
                .contains("same-origin"),
            "{site}"
        );
    }

    // A page from before the box's write contract is told to load the new one, before anything is
    // written.
    let mut stale = common::agent()
        .post(format!("{base}/api/objects"))
        .header("x-suzatary-act", "1")
        .header("sec-fetch-site", "same-origin")
        .send_json(body.clone())
        .expect("the request completes");
    assert_eq!(common::status(&stale), 426);
    assert!(
        common::body_json(&mut stale)["error"]
            .as_str()
            .unwrap_or_default()
            .contains("was not sent")
    );

    let form = common::agent()
        .post(format!("{base}/api/objects"))
        .header("x-suzatary-act", "1")
        .header("content-type", "application/x-www-form-urlencoded")
        .send(&b"objects=x"[..])
        .expect("the request completes");
    assert_eq!(common::status(&form), 403);
}

#[test]
fn a_sealed_act_from_a_phone_lands_on_the_chain() {
    let (base, caps) = writer("sync-lands");
    let before = events(&caps).len();
    let object = common::written(
        &caps.chain,
        mk_completed("file-permit", at(8), "ada", "").expect("valid"),
    );
    let mut response = post(&base, &[&object]);
    assert_eq!(
        common::status(&response),
        200,
        "{:?}",
        common::body_json(&mut response)
    );
    let body = common::body_json(&mut response);
    assert_eq!(body["adopted"], landed(&[&object]));
    assert_eq!(body["refused"], serde_json::json!([]));
    assert!(
        body["heads"]
            .as_array()
            .expect("a set")
            .contains(&serde_json::json!(seal_hash(&signature(&object)).to_hex())),
        "{body}"
    );
    assert_eq!(events(&caps).len(), before + 1);
    assert_eq!(caps.chain.verify(), Vec::<String>::new());
    let mut fold = common::get(&format!("{base}/api/fold"));
    let rows = common::body_json(&mut fold);
    let row = rows["entries"]
        .as_array()
        .expect("entries")
        .iter()
        .find(|row| row["todo"] == "file-permit")
        .expect("the todo is a row");
    assert_eq!(row["state"], "completed");
}

#[test]
fn a_change_a_phone_appended_lands_through_adoption() {
    use prodrome_store::store::{MemoryStore, Replica as _};
    let (base, caps) = writer("sync-change");
    let held = caps.chain.objects().expect("reads");
    let prints: std::collections::BTreeMap<Hash, String> = held
        .iter()
        .map(|(name, envelope)| (*name, canonical_envelope(envelope)))
        .collect();
    let tab: MemoryStore<suzatary_record::record::TodoEvent> = MemoryStore::default();
    tab.receive(
        caps.chain.tips().expect("tips").into_iter().collect(),
        &|name| prints.get(name).map(|print| print.clone().into_bytes()),
        prodrome_data::husk::Sender::Stranger,
    )
    .expect("the box's objects verify");
    let name = tab
        .append(mk_completed("file-permit", at(8), "ada", "").expect("valid"))
        .expect("the replica appends");
    let literal = String::from_utf8(tab.print(&name).expect("held")).expect("utf8");
    assert!(literal.starts_with("Change(genesis="), "{literal}");

    let signed = Envelope::Signed(common::phone().sign(&name));
    let mut response = common::act(
        &format!("{base}/api/objects"),
        &serde_json::json!({ "objects": [literal, canonical_envelope(&signed)] }),
    );
    let body = common::body_json(&mut response);
    assert_eq!(
        body["adopted"],
        serde_json::json!([name.to_hex(), seal_hash(&signed).to_hex()]),
        "{body}"
    );
    assert_eq!(body["refused"], serde_json::json!([]));
    assert!(
        caps.chain
            .tips()
            .expect("tips")
            .contains(&seal_hash(&signed)),
        "the change's signature is a head, and nothing joins it"
    );
    assert_eq!(caps.chain.verify(), Vec::<String>::new());
    let mut fold = common::get(&format!("{base}/api/fold"));
    let rows = common::body_json(&mut fold);
    let row = rows["entries"]
        .as_array()
        .expect("entries")
        .iter()
        .find(|row| row["todo"] == "file-permit")
        .expect("the todo is a row");
    assert_eq!(row["state"], "completed");
}

#[test]
fn a_re_post_appends_nothing_and_says_it_was_already_held() {
    let (base, caps) = writer("sync-idempotent");
    let object = common::written(
        &caps.chain,
        mk_completed("file-permit", at(8), "ada", "").expect("valid"),
    );
    let _ = post(&base, &[&object]);
    let after = events(&caps).len();
    let mut again = post(&base, &[&object]);
    let body = common::body_json(&mut again);
    assert_eq!(body["adopted"], serde_json::json!([]));
    assert_eq!(body["already"], landed(&[&object]));
    assert_eq!(events(&caps).len(), after);
}

#[test]
fn bytes_that_are_not_an_object_are_refused_by_name() {
    let (base, caps) = writer("sync-rehash");
    let before = events(&caps).len();
    let mut response = common::act(
        &format!("{base}/api/objects"),
        &serde_json::json!({"objects": ["Sealed(prev='', event=Nonsense())", "not a literal"]}),
    );
    assert_eq!(common::status(&response), 200);
    let body = common::body_json(&mut response);
    let refused = body["refused"].as_array().expect("refusals");
    assert_eq!(refused.len(), 2);
    for one in refused {
        assert_eq!(one["hash"], "");
        assert!(
            one["reason"]
                .as_str()
                .unwrap_or_default()
                .contains("not one canonical object"),
            "{one}"
        );
    }
    assert_eq!(events(&caps).len(), before);
}

#[test]
fn an_object_naming_another_actor_is_refused() {
    let (base, caps) = writer("sync-foreign-actor");
    let before = events(&caps).len();
    let forged = common::written(
        &caps.chain,
        mk_completed("file-permit", at(8), "triage", "").expect("valid"),
    );
    let mut response = post(&base, &[&forged]);
    let body = common::body_json(&mut response);
    assert_eq!(body["adopted"], serde_json::json!([]));
    let refused = &body["refused"][0];
    assert_eq!(refused["hash"], seal_hash(&forged).to_hex());
    assert!(
        refused["reason"]
            .as_str()
            .unwrap_or_default()
            .contains("triage"),
        "{refused}"
    );
    assert_eq!(events(&caps).len(), before);
}

#[test]
fn an_object_resting_on_nothing_the_box_holds_is_refused() {
    let (base, caps) = writer("sync-orphan");
    let before = events(&caps).len();
    let unknown = Hash::new("f".repeat(64)).expect("64 hex");
    let orphan = sealed(
        Some(&unknown),
        mk_completed("file-permit", at(8), "ada", "").expect("valid"),
    );
    let child = sealed(
        Some(&seal_hash(&orphan)),
        mk_completed("water-plants", at(9), "ada", "").expect("valid"),
    );
    let mut response = post(&base, &[&orphan, &child]);
    let body = common::body_json(&mut response);
    assert_eq!(body["adopted"], serde_json::json!([]));
    assert_eq!(
        body["refused"].as_array().expect("refusals").len(),
        4,
        "the two objects and the signatures resting on them"
    );
    assert_eq!(events(&caps).len(), before);
    assert_eq!(caps.chain.verify(), Vec::<String>::new());
}

#[test]
fn a_post_in_reverse_order_still_lands_parents_first() {
    let (base, caps) = writer("sync-order");
    let tab = common::tab(&caps.chain);
    let first = common::acted(
        &tab,
        mk_completed("file-permit", at(8), "ada", "").expect("valid"),
    );
    let second = common::acted(
        &tab,
        mk_reopened("file-permit", at(9), "ada", "").expect("valid"),
    );
    let mut response = post(&base, &[&second, &first]);
    let body = common::body_json(&mut response);
    assert_eq!(
        body["adopted"],
        landed(&[&first, &second]),
        "parents first, whatever order they arrived in"
    );
    let heads = body["heads"].as_array().expect("a set");
    assert!(heads.contains(&serde_json::json!(seal_hash(&signature(&second)).to_hex())));
    assert!(!heads.contains(&serde_json::json!(seal_hash(&first).to_hex())));
    assert_eq!(caps.chain.verify(), Vec::<String>::new());
}

/// Two writes land, so the first is no head; the third name is one the box never saw.
#[test]
fn a_read_and_its_304_name_the_writes_their_state_holds() {
    let (base, caps) = writer("read-holds");
    let tab = common::tab(&caps.chain);
    let first = common::acted(
        &tab,
        mk_completed("file-permit", at(8), "ada", "").expect("valid"),
    );
    let second = common::acted(
        &tab,
        mk_reopened("file-permit", at(9), "ada", "").expect("valid"),
    );
    assert_eq!(common::status(&post(&base, &[&first, &second])), 200);

    let covered = seal_hash(&first).to_hex();
    let wrote = format!("{covered},{}", "0".repeat(64));
    let asked = |wrote: &str, tag: &str| {
        common::agent()
            .get(&format!("{base}/api/tip"))
            .header("x-suzatary-wrote", wrote)
            .header("if-none-match", tag)
            .call()
            .expect("the request completes")
    };
    let said = |response: &ureq::http::Response<ureq::Body>, name: &str| {
        let value = response.headers().get(name).expect("the answer says it");
        value.to_str().expect("text").to_owned()
    };
    let read = asked(&wrote, "\"none\"");
    assert_eq!(common::status(&read), 200);
    assert_eq!(said(&read, "x-suzatary-holds"), covered);
    let unchanged = asked(&wrote, &said(&read, "etag"));
    assert_eq!(common::status(&unchanged), 304);
    assert_eq!(said(&unchanged, "x-suzatary-holds"), covered);
    assert_eq!(common::status(&asked("not a name", "\"none\"")), 400);
}

#[test]
fn divergence_leaves_both_heads_and_the_box_writes_nothing() {
    let (base, caps) = writer("sync-merge");
    let (one, other) = (common::tab(&caps.chain), common::tab(&caps.chain));
    let before = caps.chain.objects().expect("reads").len();
    let mine = common::acted(
        &one,
        mk_completed("file-permit", at(8), "ada", "").expect("valid"),
    );
    let theirs = common::acted(
        &other,
        mk_completed("water-plants", at(8), "ada", "").expect("valid"),
    );
    assert_eq!(common::status(&post(&base, &[&mine])), 200);
    let mut response = post(&base, &[&theirs]);
    let body = common::body_json(&mut response);
    let heads = body["heads"].as_array().expect("a set");
    for name in [&mine, &theirs].map(|object| seal_hash(&signature(object))) {
        assert!(heads.contains(&serde_json::json!(name.to_hex())), "{body}");
    }
    assert_eq!(
        caps.chain.objects().expect("reads").len(),
        before + 4,
        "the two posts and their signatures, and nothing the box wrote"
    );
    assert_eq!(caps.chain.verify(), Vec::<String>::new());

    let mut fold = common::get(&format!("{base}/api/fold"));
    let rows = common::body_json(&mut fold);
    for todo in ["file-permit", "water-plants"] {
        let row = rows["entries"]
            .as_array()
            .expect("entries")
            .iter()
            .find(|row| row["todo"] == todo)
            .unwrap_or_else(|| panic!("{todo} is a row"));
        assert_eq!(row["state"], "completed", "{todo}");
    }
}

/// Nothing is clamped: a future-dated `at` is stored as written.
#[test]
fn the_phones_at_is_stored_as_the_phone_claimed_it() {
    let (base, caps) = writer("sync-at");
    let claimed = prodrome_data::literal::Datetime::new(2031, 1, 2, 3, 4, 5, 0).expect("real");
    let object = common::written(
        &caps.chain,
        mk_completed("file-permit", claimed, "ada", "").expect("valid"),
    );
    assert_eq!(common::status(&post(&base, &[&object])), 200);
    assert!(
        events(&caps)
            .iter()
            .any(|event| event.header.todo.as_str() == "file-permit" && event.header.at == claimed),
        "the claimed instant is stored as written"
    );
}

/// `since` names the frontier an answer named; one the box does not hold is answered as a replica
/// holding nothing, and says so; a post naming its frontier is answered with one its next pull
/// lacks nothing from.
#[test]
fn the_skeleton_since_answers_only_what_the_caller_lacks() {
    let (base, caps) = writer("sync-since");
    let heads: Vec<String> = caps
        .chain
        .tips()
        .expect("derives")
        .iter()
        .map(|head| head.to_hex())
        .collect();

    let mut all = common::get(&format!("{base}/api/skeleton"));
    let everything = common::body_json(&mut all);
    let held = everything["nodes"].as_array().expect("nodes").len();
    assert!(held > 0);
    assert_eq!(
        everything["heads"],
        serde_json::json!({ "are": "these", "heads": heads })
    );
    assert_eq!(everything["frontier"]["count"], held);
    let since = everything["frontier"]["digest"]
        .as_str()
        .expect("a frontier")
        .to_owned();

    let mut caught_up = common::get(&format!("{base}/api/skeleton?since={since}"));
    let quiet = common::body_json(&mut caught_up);
    assert_eq!(quiet["nodes"], serde_json::json!([]));
    assert_eq!(quiet["since"], "Known");

    let object = common::written(
        &caps.chain,
        mk_completed("file-permit", at(8), "ada", "").expect("valid"),
    );
    assert_eq!(common::status(&post(&base, &[&object])), 200);
    let mut behind = common::get(&format!("{base}/api/skeleton?since={since}"));
    let missing = common::body_json(&mut behind);
    assert_eq!(
        missing["nodes"].as_array().expect("nodes").len(),
        2,
        "the object and its signature"
    );
    assert_eq!(missing["nodes"][0]["hash"], seal_hash(&object).to_hex());

    let stranger = "e".repeat(64);
    let mut unknown = common::get(&format!("{base}/api/skeleton?since={stranger}"));
    let fallen = common::body_json(&mut unknown);
    assert_eq!(fallen["since"], "Unknown");
    assert_eq!(
        fallen["nodes"],
        serde_json::json!([]),
        "a frontier let go sends nothing"
    );

    // A post naming its frontier: its receipt's frontier reaches what it posted, so the next
    // pull from it sends nothing.
    let next = common::written(
        &caps.chain,
        mk_completed("file-permit", at(9), "ada", "").expect("valid"),
    );
    let since = missing["frontier"]["digest"].as_str().expect("a frontier");
    let literals = [
        canonical_envelope(&next),
        canonical_envelope(&signature(&next)),
    ];
    let mut receipt = common::act(
        &format!("{base}/api/objects"),
        &serde_json::json!({ "objects": literals, "since": since }),
    );
    let receipt = common::body_json(&mut receipt);
    assert_eq!(receipt["since"], "Known");
    let mut after = common::get(&format!(
        "{base}/api/skeleton?since={}",
        receipt["frontier"]["digest"].as_str().expect("a frontier")
    ));
    assert_eq!(
        common::body_json(&mut after)["nodes"],
        serde_json::json!([])
    );

    // A `since` that is not a frontier is a refusal, not a guess: heads are not one.
    for wrong in ["beef".to_owned(), heads.join(",")] {
        assert_eq!(
            common::status(&common::get(&format!("{base}/api/skeleton?since={wrong}"))),
            400,
            "{wrong}"
        );
    }
}

#[test]
fn me_names_the_actor_or_says_this_login_cannot_seal() {
    if !common::has_ipv6_loopback("me_names_the_actor_or_says_this_login_cannot_seal") {
        return;
    }
    let whois = common::FakeWhois::new()
        .naming(common::v4(), ada())
        .naming(common::v6(), guest());
    let fakes = Fakes::new("sync-me").whois(whois);
    let caps = Arc::new(fakes);
    let deployment = common::deployment([ada(), guest()], [(ada(), common::actor("ada"))]);
    let base = common::start(Arc::clone(&caps), deployment.clone(), Vec::new());
    let base6 = common::Server::new(Arc::clone(&caps), deployment, Vec::new())
        .v6()
        .start()
        .base;

    let mut mine = common::get(&format!("{base}/api/me"));
    let body = common::body_json(&mut mine);
    assert_eq!(body["login"], "ada@example.com");
    assert_eq!(body["actor"], "ada");

    let mut theirs = common::get(&format!("{base6}/api/me"));
    let viewer = common::body_json(&mut theirs);
    assert_eq!(viewer["login"], "guest@example.com");
    assert!(viewer["actor"].is_null(), "a viewer may not seal: {viewer}");
}

/// A `Created` for an unknown todo is taken; only what `suzatary_api::sync` names is refused.
#[test]
fn the_sync_route_has_no_opinions_beyond_the_four_refusals() {
    let (base, caps) = writer("sync-no-opinions");
    let object = common::written(
        &caps.chain,
        mk_created("brandnew", at(8), "ada", "", "").expect("valid"),
    );
    let mut response = post(&base, &[&object]);
    let body = common::body_json(&mut response);
    assert_eq!(body["refused"], serde_json::json!([]));
    assert_eq!(body["adopted"], landed(&[&object]));
    assert_eq!(caps.chain.verify(), Vec::<String>::new());
}
