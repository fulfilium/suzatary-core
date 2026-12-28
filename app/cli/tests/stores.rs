//! The secretary's stores as replicas a tab pulls: what a replica lacks, by heads, and the
//! decorations only the box can give, by content; and the topic stores, which a tab also writes.

use crate::common;
use common::scene::{Live, Want, Want::Len, World, has, is, text};
use common::{FakeModel, Fakes, signed_by};

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::sync::Arc;

fn writing(tag: &str) -> Live {
    World::ada(tag)
        .model(FakeModel::saying([
            r#"{"say": "= Drafted\n\nHere is the reply.",
            "calls": [{"verb": "propose_email", "args": {
              "account": "her@example.invalid",
              "to": "counsel@example.test",
              "subject": "The deed",
              "body": "Sending the deed today.",
              "why": "Counsel asked for it.",
              "sources": "mail:a1b2c3d4e5f6"
            }}]}"#,
            r#"{"say": "Proposed."}"#,
        ]))
        .start()
}

fn answered(live: &Live) -> String {
    common::exchange(&live.base, "The deed", "write to counsel").0
}

fn objects(live: &Live, store: &str, since: &str) -> Value {
    let path = format!("/api/stores/{store}/objects?since={since}");
    live.get(store, &path).expect(200, &[]).body
}

/// What only the box can give is asked by content: a stored answer's block by its sha, and a
/// proposal's drawing by its index.
#[test]
fn the_decorations_are_asked_by_content() {
    let live = writing("stores-dress");
    let id = answered(&live);
    let reading = common::reading(&live.base, &id, &[]);
    let block = reading["turns"]
        .as_array()
        .expect("turns")
        .iter()
        .filter(|turn| turn["who"] == "model")
        .flat_map(|turn| turn["blocks"].as_array().expect("a model's blocks").clone())
        .next()
        .expect("the answer has a block");
    let sha = suzatary_base::answer::sha(block["source"].as_str().expect("a source"));
    let conversation = format!("/api/secretary/conversations/{id}");
    assert_eq!(block["drawing"]["is"], "html");
    live.get("block", &format!("{conversation}/blocks/{sha}"))
        .expect(
            200,
            &[("/html", is(block["drawing"]["html"].clone()))], // the tab dresses the block with the box's rendering
        );
    // A list's answer is each one's answer, in order: the conversation that is not there is
    // refused alone. An email draws nothing against a chain, so its row is the replica's.
    let drawn = |step: &str, asked: &str| live.get(step, &format!("/api/secretary/drawn{asked}"));
    let id = conversation.rsplit('/').next().expect("the path names it");
    let card = json!({ "row": reading["proposals"][0], "value": "absent" });
    drawn("drawn", &format!("?of={id}:0.0,gone:0,{id}:9,{id}:0")).expect(
        200,
        &[
            ("/answers/0/cards/proposals", is(json!([card, card]))),
            ("/answers/0/cards/title", is(reading["title"].clone())),
            ("/answers/1/type", is(json!("Refused"))),
            ("/answers/1/status", is(json!(404))),
            ("/answers/2/status", is(json!(404))),
            ("/answers/3/cards/proposals", is(json!([card]))),
        ],
    );
    for asked in ["", "?of=", "?of=x", "?of=x:", "?of=x:y", "?of=x:0,"] {
        drawn(&format!("{asked:?} names no proposal"), asked).expect(400, &[]);
    }
}

const KEPT: &str = "private, max-age=31536000, immutable";

/// Each object of a store by name, with its literal, asked by the names its skeleton gives and
/// checked against its name.
fn literals(live: &Live, store: &str) -> BTreeMap<String, String> {
    let skeleton = skeleton_of(live, store);
    let mut names: Vec<&str> = skeleton["nodes"]
        .as_array()
        .expect("nodes")
        .iter()
        .map(|node| node["hash"].as_str().expect("a name"))
        .collect();
    names.sort_unstable();
    let path = format!("/api/stores/{store}/content?hashes={}", names.join(","));
    pairs(&live.get("literals", &path).expect(200, &[]).body)
        .into_iter()
        .inspect(|(hash, literal)| {
            assert_eq!(
                hex::encode(<sha2::Sha256 as sha2::Digest>::digest(literal.as_bytes())),
                *hash
            );
        })
        .collect()
}

/// The (name, literal) of each object of a content answer, in its order.
fn pairs(body: &Value) -> Vec<(String, String)> {
    body["objects"]
        .as_array()
        .expect("objects")
        .iter()
        .map(|object| {
            (
                object["hash"].as_str().expect("a name").to_owned(),
                object["literal"].as_str().expect("a literal").to_owned(),
            )
        })
        .collect()
}

fn skeleton_of(live: &Live, store: &str) -> Value {
    let path = format!("/api/stores/{store}/skeleton");
    // The fixture's skeleton fits one piece.
    live.get(store, &path).expect(200, &[("/rest", is(0))]).body
}

/// Every object of each store is asked for by its name and answered with its literal, kept for
/// good but the lines', whose line becomes its husk once its last key retires; the same question
/// asked after the store moved answers the same bytes.
#[test]
fn a_store_s_objects_are_asked_for_by_hash_and_kept_for_good() {
    let live = writing("stores-content");
    let _ = answered(&live);
    for store in ["inbox", "lines"] {
        let held = literals(&live, store);
        let names: Vec<&str> = held.keys().map(String::as_str).collect();
        let path = format!("/api/stores/{store}/content?hashes={}", names.join(","));
        let cache = if store == "lines" { "no-store" } else { KEPT };
        let first = live
            .get(store, &path)
            .expect(200, &[])
            .with_header("cache-control", cache);
        assert_eq!(
            pairs(&first.body).into_iter().collect::<BTreeMap<_, _>>(),
            held,
            "{store}: the literal of each object asked"
        );
        // The lines and the inbox move: another conversation is opened.
        let _ = common::opened(&live.base, &format!("After {store}"));
        assert_ne!(literals(&live, "lines").len(), 0);
        let again = live
            .get(store, &path)
            .expect(200, &[])
            .with_header("cache-control", cache);
        assert_eq!(again.text, first.text, "{store}: asked again");
    }
    // Every other answer stays `no-store`, a stream's included, whose own header says less.
    for path in [
        "/api/stores/inbox/skeleton",
        "/api/stores/events",
        "/api/tip",
    ] {
        let answer = common::get(&format!("{}{path}", live.base));
        assert_eq!(
            answer
                .headers()
                .get("cache-control")
                .and_then(|value| value.to_str().ok()),
            Some("no-store"),
            "{path}"
        );
    }
}

/// A hash a store does not hold is refused as any other is, whoever holds it: another store, a
/// chain, or nothing; and a refusal is never kept.
#[test]
fn a_hash_outside_the_store_is_refused_as_an_unknown_one() {
    let live = writing("stores-content-refused");
    let _ = answered(&live);
    let inbox = literals(&live, "inbox");
    let lines = literals(&live, "lines");
    let chain = live.get("tip", "/api/tip").expect(200, &[]).body["heads"][0]
        .as_str()
        .expect("a head")
        .to_owned();
    let nowhere = "0".repeat(64);
    let refused = |path: &str, hash: &str| {
        let answer = live
            .get(path, path)
            .with_header("cache-control", "no-store"); // a refusal is never kept
        (answer.status, answer.text.replace(hash, "<hash>"))
    };
    let first_of = |held: &BTreeMap<String, String>| held.keys().next().expect("an object").clone();
    let unknown = refused(
        &format!("/api/stores/lines/content?hashes={nowhere}"),
        &nowhere,
    );
    assert_eq!(unknown.0, 404);
    for (path, hash) in [
        (
            format!("/api/stores/lines/content?hashes={}", first_of(&inbox)),
            first_of(&inbox),
        ),
        (
            format!("/api/stores/lines/content?hashes={chain}"),
            chain.clone(),
        ),
        (
            format!("/api/stores/inbox/content?hashes={}", first_of(&lines)),
            first_of(&lines),
        ),
        (
            format!("/api/content?hashes={}", first_of(&lines)),
            first_of(&lines),
        ),
    ] {
        assert_eq!(refused(&path, &hash), unknown, "{path}");
    }
    // One held and one not refuses the whole question.
    let mut both = [first_of(&lines), nowhere.clone()];
    both.sort();
    assert_eq!(
        refused(
            &format!("/api/stores/lines/content?hashes={}", both.join(",")),
            &nowhere
        ),
        unknown
    );
    // A store a tab does not hold is no store.
    live.get(
        "no such store",
        &format!("/api/stores/memory/content?hashes={nowhere}"),
    )
    .expect(404, &[]);
}

/// The question is bounded and spelled one way: one to sixty-four names, ascending, none twice.
#[test]
fn a_content_question_is_bounded() {
    use suzatary_api::query::MOST_HASHES;
    let live = writing("stores-content-bound");
    let names: Vec<String> = (0..=MOST_HASHES).map(|n| format!("{n:064x}")).collect();
    let at = |hashes: &str| {
        let path = format!("/api/stores/lines/content?hashes={hashes}");
        live.get(&format!("hashes {hashes:.40}"), &path)
    };
    for asked in [
        String::new(),
        names.join(","),
        format!("{},{}", names[1], names[0]),
        format!("{},{}", names[0], names[0]),
        "not-a-hash".to_owned(),
    ] {
        at(&asked)
            .expect(400, &[])
            .with_header("cache-control", "no-store");
    }
    live.get("no hashes at all", "/api/stores/lines/content")
        .expect(400, &[]);
    // Sixty-four names are a question, of objects this store does not hold.
    at(&names[..MOST_HASHES].join(",")).expect(404, &[]);
}

/// A chain's objects are asked for by hash too, at the bare path and the chain's own.
#[test]
fn a_chain_s_objects_are_asked_for_by_hash() {
    let live = writing("stores-content-chain");
    let name = live.get("me", "/api/me").expect(200, &[]).body["chains"][0]
        .as_str()
        .expect("the chain's name")
        .to_owned();
    let (_, prints) = common::fetched(&live.base, "/api");
    let mut held: Vec<(String, String)> = prints
        .iter()
        .map(|(hash, literal)| {
            (
                hash.to_hex(),
                String::from_utf8(literal.clone()).expect("a literal"),
            )
        })
        .collect();
    held.sort_unstable();
    held.truncate(suzatary_api::query::MOST_HASHES);
    let names: Vec<&str> = held.iter().map(|(name, _)| name.as_str()).collect();
    for path in ["/api".to_owned(), format!("/api/{name}")] {
        let at = format!("{path}/content?hashes={}", names.join(","));
        let answer = live
            .get(&path, &at)
            .expect(200, &[])
            .with_header("cache-control", KEPT);
        assert_eq!(pairs(&answer.body), held, "{path}");
    }
}

/// Each node hashes to its name and is sized as the skeleton says, and after an erasure a line no
/// sent key opens comes as its husk, its words never leaving the box.
#[test]
fn the_lines_skeleton_and_their_content_are_the_whole_pull() {
    let live = writing("stores-skeleton");
    let id = answered(&live);
    let whole = skeleton_of(&live, "lines");
    assert_eq!(whole["heads"]["are"], "these");
    let held = literals(&live, "lines");
    for node in whole["nodes"].as_array().expect("nodes") {
        let hash = node["hash"].as_str().expect("a name");
        assert_eq!(node["size"], held[hash].len(), "{hash}");
    }
    let _ = common::erased(&live.base, &id, &[0]);
    let after = skeleton_of(&live, "lines");
    let keys = after["keys"].as_object().expect("keys");
    let nodes = after["nodes"].as_array().expect("nodes");
    let mut names: Vec<&str> = nodes
        .iter()
        .map(|node| node["hash"].as_str().expect("a name"))
        .collect();
    names.sort_unstable();
    let path = format!("/api/stores/lines/content?hashes={}", names.join(","));
    let answered = live.get("content", &path).expect(200, &[]).body;
    let by_name: BTreeMap<&str, &Value> = answered["objects"]
        .as_array()
        .expect("objects")
        .iter()
        .map(|object| (object["hash"].as_str().expect("a name"), object))
        .collect();
    let mut husks = 0;
    for node in nodes {
        let hash = node["hash"].as_str().expect("a name");
        let line_keys: Vec<&str> = node["header"]["keys"]
            .as_array()
            .map(|keys| {
                keys.iter()
                    .map(|key| key.as_str().expect("a key"))
                    .collect()
            })
            .unwrap_or_default();
        let opens = line_keys.iter().any(|key| keys.contains_key(*key));
        let object = by_name[hash];
        match object["held"].as_str().expect("held") {
            "husk" => {
                husks += 1;
                assert!(
                    !line_keys.is_empty() && !opens,
                    "{hash}: husked though a key opens it"
                );
                let husk = object["husk"].as_str().expect("a husk");
                assert_eq!(node["size"], husk.len(), "{hash}");
                assert!(
                    husk.len() < held[hash].len(),
                    "{hash}: the husk drops the words"
                );
            }
            held_as => {
                assert_eq!(held_as, "literal");
                assert!(
                    line_keys.is_empty() || opens,
                    "{hash}: no key opens it, yet its words were sent"
                );
                let literal = object["literal"].as_str().expect("a literal");
                assert_eq!(
                    hex::encode(<sha2::Sha256 as sha2::Digest>::digest(literal.as_bytes())),
                    hash
                );
            }
        }
    }
    assert!(husks > 0, "the erased turn's line comes as its husk");
    let since = after["frontier"]["digest"].as_str().expect("a frontier");
    live.get(
        "nothing since",
        &format!("/api/stores/lines/skeleton?since={since}"),
    )
    .expect(
        200,
        &[
            ("/nodes", is(json!([]))),
            ("/keys", is(json!({}))),
            ("/heads", is(json!({"are": "held"}))),
        ],
    );
}

fn topics_begun(live: &Live) -> (prodrome_data::event::Hash, Vec<String>) {
    let all = live
        .get(
            "the box began the store",
            "/api/stores/topics/objects?since=",
        )
        .expect(200, &[("/objects", Len(1))])
        .body;
    let genesis =
        prodrome_data::event::Hash::new(all["objects"][0]["hash"].as_str().expect("a name"))
            .expect("a name");
    let heads = all["heads"]
        .as_array()
        .expect("heads")
        .iter()
        .map(|head| head.as_str().expect("a name").to_owned())
        .collect();
    (genesis, heads)
}

fn added(
    genesis: &prodrome_data::event::Hash,
    deps: Vec<prodrome_data::event::Hash>,
    actor: &str,
) -> prodrome_data::event::Envelope<suzatary_topics::secretary::topics::reading::MembershipEvent> {
    let event =
        prodrome_tags::membership::added::<suzatary_topics::secretary::topics::reading::Topics>(
            "round:default/0"
                .parse::<suzatary_base::topic_target::Target>()
                .expect("a target"),
            suzatary_topics::secretary::topics::topic::Topic::new("travel").expect("a topic"),
            prodrome_data::literal::Datetime::new(2026, 9, 2, 12, 0, 0, 0).expect("an instant"),
            common::actor(actor),
        );
    prodrome_data::event::Envelope::Change(
        prodrome_data::change::mk_change(*genesis, deps, event).expect("a change"),
    )
}

/// The asks the box recorded as refused changes.
fn recorded(live: &Live) -> Vec<String> {
    objects(live, "asks", "")["objects"]
        .as_array()
        .expect("objects")
        .iter()
        .filter_map(|o| o["literal"].as_str())
        .filter(|literal| literal.starts_with("Change("))
        .map(str::to_owned)
        .collect()
}

/// A change resting on what the box does not hold waits recorded nowhere, and one resting on a
/// change refused for good is refused for good and recorded once in the asks, however often posted.
#[test]
fn a_trusted_tab_writes_a_topic_as_its_own_actor() {
    let live = writing("stores-topic");
    let (genesis, _) = topics_begun(&live);
    let phone = common::phone();
    let post = |step: &str, prints: &[String]| {
        live.post(
            step,
            "/api/stores/topics/objects",
            &json!({ "objects": prints }),
        )
        .expect(200, &[])
        .body
    };
    let prints = signed_by(&added(&genesis, Vec::new(), "ada"), &phone);
    let receipt = post("taken", &prints);
    assert_eq!(
        receipt["adopted"].as_array().map(Vec::len),
        Some(2),
        "{receipt}"
    );
    let heads = &receipt["heads"];
    assert_eq!(objects(&live, "topics", "")["heads"], *heads);
    assert_eq!(
        post("again", &prints)["already"].as_array().map(Vec::len),
        Some(2)
    );
    let refused = post(
        "foreign",
        &signed_by(&added(&genesis, Vec::new(), "triage"), &phone),
    );
    text(
        "foreign",
        refused["refused"][0]["reason"].as_str().unwrap_or_default(),
        [has("triage's")],
    );
    assert_eq!(objects(&live, "topics", "")["heads"], *heads);
    assert_eq!(recorded(&live), Vec::<String>::new());

    let unheld = prodrome_data::event::Hash::new("f".repeat(64)).expect("a name");
    let orphan = added(&genesis, vec![unheld], "ada");
    assert_eq!(
        post("orphan", &signed_by(&orphan, &phone))["refused"][0]["kind"],
        "later"
    );
    assert_eq!(recorded(&live), Vec::<String>::new());

    let triage = added(&genesis, Vec::new(), "triage");
    let on_theirs = added(
        &genesis,
        vec![prodrome_data::event::seal_hash(&triage)],
        "ada",
    );
    let mut objects = vec![prodrome_data::event::canonical_envelope(&triage)];
    objects.extend(signed_by(&on_theirs, &phone));
    objects.push(prodrome_data::event::canonical_envelope(&on_theirs));
    for _ in 0..2 {
        let receipt = post("rests on a refused change", &objects);
        assert!(
            receipt["refused"]
                .as_array()
                .is_some_and(|all| all.iter().all(|r| r["kind"] == "final")),
            "{receipt}"
        );
    }
    let refusals = recorded(&live);
    assert_eq!(refusals.len(), 1, "{refusals:?}");
    let name = prodrome_data::event::seal_hash(&on_theirs);
    text(
        "the one record",
        &refusals[0],
        [has(&name.to_hex()), has("store='topics'")],
    );
}

/// An untrusted or unsigned change is refused and recorded nowhere.
#[test]
fn only_a_trusted_device_of_a_mapped_peer_writes_a_topic() {
    let live = writing("stores-topic-refused");
    let (genesis, heads) = topics_begun(&live);
    let change = added(&genesis, Vec::new(), "ada");
    let stranger = prodrome_dag::sign::Secret::new(&"7".repeat(64)).expect("a seed");
    for posted in [
        signed_by(&change, &stranger),
        vec![prodrome_data::event::canonical_envelope(&change)],
    ] {
        live.post(
            "untrusted",
            "/api/stores/topics/objects",
            &json!({ "objects": posted }),
        )
        .expect(
            200,
            &[("/refused/0/kind", is("trust")), ("/adopted", Len(0))],
        );
    }
    assert_eq!(recorded(&live), Vec::<String>::new());
    // A login the deployment names no writer for only reads.
    let viewer = {
        let whois = common::FakeWhois::new().naming(common::v4(), common::ada());
        let fakes = Fakes::new("stores-topic-viewer").whois(whois);
        let deployment = common::deployment([common::ada()], []);
        common::Server::new(Arc::new(fakes), deployment, Vec::new())
            .start()
            .base
    };
    let begun = common::get(&format!("{viewer}/api/stores/topics/objects?since="));
    let begun = common::body_json(&mut { begun });
    let viewer_genesis =
        prodrome_data::event::Hash::new(begun["objects"][0]["hash"].as_str().expect("a name"))
            .expect("a name");
    let asked = json!({
        "objects": signed_by(&added(&viewer_genesis, Vec::new(), "ada"), &common::phone())
    });
    assert_eq!(
        common::status(&common::act(
            &format!("{viewer}/api/stores/topics/objects"),
            &asked
        )),
        403
    );
    let after = common::body_json(&mut common::get(&format!(
        "{viewer}/api/stores/topics/objects?since="
    )));
    assert_eq!(after["heads"], begun["heads"]);
    assert_eq!(objects(&live, "topics", "")["heads"], json!(heads));
}

/// Each key one more than the last.
struct Counting(std::sync::atomic::AtomicU8);

impl suzatary_base::capability::Entropy for Counting {
    fn fill(&self, bytes: &mut [u8]) -> Result<(), String> {
        bytes.fill(self.0.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        Ok(())
    }
}

/// The box keeps an opening line's key for the lines' pull to hand every device, and a key posted
/// to a store that takes none refuses the post.
#[test]
fn a_tab_opens_a_conversation_and_a_refused_line_s_key_is_kept_nowhere() {
    use suzatary_conversations::secretary::store::{Entry, Kind, Namer, Title};
    use suzatary_lines::secretary::line_event::LineEvent;
    use suzatary_memory::secretary::words::Words;
    let live = writing("stores-lines");
    let _ = answered(&live);
    let genesis = prodrome_data::event::Hash::new(
        skeleton_of(&live, "lines")["geneses"][0]
            .as_str()
            .expect("the lines began"),
    )
    .expect("a name");
    let at = prodrome_data::literal::Datetime::new(2026, 9, 2, 11, 0, 0, 0).expect("an instant");
    let entropy = Counting(std::sync::atomic::AtomicU8::new(7));
    let change = |line: LineEvent| {
        prodrome_data::event::Envelope::Change(
            prodrome_data::change::mk_change(genesis, Vec::new(), line).expect("a change"),
        )
    };
    let (open, open_keys) = LineEvent::begin(
        common::actor("ada"),
        &Entry::Opened {
            at,
            title: Words::kept("Trip".to_owned()),
            model: String::new(),
            kind: Kind::Topic,
        },
        &entropy,
    )
    .expect("a line");
    let (forged, forged_keys) = LineEvent::write(
        open.conversation().clone(),
        common::actor("ada"),
        1,
        &Entry::Titled {
            at,
            title: Words::kept(Title::new("Theirs").expect("a title")),
            by: Namer::Person {
                actor: "bob".to_owned(),
            },
        },
        &entropy,
    )
    .expect("a line");
    let (open, forged) = (change(open), change(forged));
    let hex = |keys: &[suzatary_memory::secretary::locked_text::TextKey]| -> Vec<String> {
        keys.iter().map(|key| hex::encode(key.bytes())).collect()
    };
    let name =
        |o: &prodrome_data::event::Envelope<LineEvent>| prodrome_data::event::seal_hash(o).to_hex();
    let posted = json!({
        "objects": signed_by(&open, &common::phone()).into_iter()
            .chain(signed_by(&forged, &common::phone())).collect::<Vec<_>>(),
        "keys": { name(&open): hex(&open_keys), name(&forged): hex(&forged_keys) },
    });
    live.post("open and forge", "/api/stores/lines/objects", &posted)
        .expect(
            200,
            &[
                ("/adopted", Len(2)),
                ("/refused/0/hash", is(name(&forged))),
                ("/refused/0/kind", is("final")),
            ],
        );
    let keys = skeleton_of(&live, "lines")["keys"].clone();
    assert!(
        keys.get(open_keys[0].name().to_string()).is_some(),
        "{keys}"
    );
    assert!(
        keys.get(forged_keys[0].name().to_string()).is_none(),
        "{keys}"
    );

    // The post's own fault, in this build's word for it.
    let keyed = json!({ "objects": [], "keys": { name(&open): hex(&open_keys) } });
    live.post(
        "keys to a store that takes none",
        "/api/stores/topics/objects",
        &keyed,
    )
    .expect(422, &[]);
}

/// A posted line, sealed, of a conversation `title` the box holds.
fn a_line_posted(live: &Live, title: &str) -> common::Sealed {
    let id = common::opened(&live.base, title);
    common::sealed(
        &live.base,
        &id,
        &common::question(&live.base, "is it due?", Vec::new(), Vec::new()),
    )
}

/// Keys travel beside the lines they open and nothing else, and no key of a refused post is kept.
#[test]
fn a_key_beside_anything_but_a_posted_line_is_refused() {
    let live = writing("stores-keys-beside");
    let posted = a_line_posted(&live, "keys beside");
    let signature = posted.body["objects"]
        .as_array()
        .expect("objects")
        .iter()
        .filter_map(|o| o.as_str())
        .find(|o| o.starts_with("Signed("))
        .expect("a signature");
    let signature_name = prodrome_data::event::seal_hash(
        &prodrome_data::event::parse_envelope::<suzatary_lines::secretary::line_event::LineEvent>(
            &suzatary_lines::secretary::line_event::LineVocabulary,
            signature,
        )
        .expect("parses"),
    );
    let mut body = posted.body.clone();
    body["keys"][signature_name.to_hex()] = json!([hex::encode([0x5a_u8; 32])]);
    live.post(
        "a key beside a signature",
        "/api/stores/lines/objects",
        &body,
    )
    .expect(422, &[]);
}

/// A post this build does not read is another build's (409, which the page posts again), never the
/// post's fault, and one it reads and refuses whole stays a 400.
#[test]
fn a_post_of_another_build_names_the_build() {
    let live = writing("stores-another-build");
    let posted = a_line_posted(&live, "another build");
    let mut shaped = posted.body.clone();
    shaped["asked_by"] = json!("a field this build does not know");
    live.post(
        "a field it does not know",
        "/api/stores/lines/objects",
        &shaped,
    )
    .expect(409, &[("", has("another build"))]);
    live.post(
        "a store it does not know",
        "/api/stores/notes/objects",
        &posted.body,
    )
    .expect(409, &[("", has("another build"))]);
}

/// The page's table (`written.failed`) refuses a 413 or 422 piece for good, while a 400 would be
/// read as another build's and the piece posted again for ever.
#[test]
fn every_fault_of_a_post_is_413_or_422() {
    use suzatary_api::routes::{MAX_POSTED, MAX_POSTED_BYTES};
    let live = writing("stores-faults");
    let zeros = "0".repeat(64);
    let faults = [
        (
            "over the cap",
            json!({ "objects": ["x".repeat(MAX_POSTED_BYTES)], "since": "", "keys": {} }),
            413,
        ),
        ("an array", json!([]), 422),
        ("a string", json!("post"), 422),
        (
            "a bad frontier",
            json!({ "objects": [], "since": "not a frontier", "keys": {} }),
            422,
        ),
        (
            "a key that is no key",
            json!({ "objects": [], "since": "", "keys": { &zeros: ["zz"] } }),
            422,
        ),
        (
            "a key beside no line",
            json!({ "objects": [], "since": "", "keys": { &zeros: [&zeros] } }),
            422,
        ),
        (
            "too many objects",
            json!({ "objects": vec!["Change(junk)"; MAX_POSTED + 1], "since": "", "keys": {} }),
            422,
        ),
    ];
    for (fault, body, status) in faults {
        live.post(fault, "/api/stores/lines/objects", &body)
            .expect(status, &[]);
    }
}

/// A trusted tab's dismissal of the card the box filed is taken at the inbox's door beside its
/// signature, and the same bytes posted again are answered as held.
#[test]
fn a_trusted_tab_taps_a_filed_card_and_a_retry_is_held() {
    use prodrome_data::event::{Envelope, Hash};
    use suzatary_inbox::secretary::inbox::ProposalId;
    use suzatary_inbox::secretary::inbox_event::{InboxEvent, Said};
    use suzatary_inbox::secretary::tap_answer::TapAnswer;
    let live = writing("stores-tap");
    let _ = answered(&live);
    let skeleton = skeleton_of(&live, "inbox");
    let genesis =
        Hash::new(skeleton["geneses"][0].as_str().expect("the inbox began")).expect("a name");
    let asking = skeleton["nodes"]
        .as_array()
        .expect("nodes")
        .iter()
        .find(|node| node["header"]["node"] == "asked")
        .expect("the box filed a card");
    let tap: Envelope<InboxEvent> = Envelope::Change(
        prodrome_data::change::mk_change(
            genesis,
            vec![Hash::new(asking["hash"].as_str().expect("a name")).expect("a name")],
            InboxEvent {
                proposal: ProposalId::new(asking["header"]["proposal"].as_str().expect("an id"))
                    .expect("an id"),
                at: prodrome_data::literal::Datetime::new(2026, 12, 1, 9, 0, 0, 0)
                    .expect("an instant"),
                actor: common::actor("ada"),
                said: Said::Tapped(TapAnswer::Dismiss {
                    reason: "not now".to_owned(),
                }),
            },
        )
        .expect("a change"),
    );
    let post = |step: &str, wants: &[(&str, Want)]| {
        let body = json!({ "objects": signed_by(&tap, &common::phone()) });
        live.post(step, "/api/stores/inbox/objects", &body)
            .expect(200, wants);
    };
    post("first", &[("/adopted", Len(2))]);
    post("again", &[("/adopted", Len(0)), ("/already", Len(2))]);
}

/// A trusted tab's ask is taken at the asks' door and performed by the executor, which answers it
/// once in the box's words: this fixture holds no fact 7, so the answer declines.
#[test]
fn a_trusted_tab_asks_and_the_box_answers_once() {
    use prodrome_data::event::Envelope;
    use suzatary_stores::asks::{Ask, AskEvent};
    let live = writing("stores-ask");
    let begun = objects(&live, "asks", "");
    let genesis = prodrome_data::event::Hash::new(
        begun["objects"][0]["hash"]
            .as_str()
            .expect("the box began the asks"),
    )
    .expect("a name");
    let ask = Envelope::Change(
        prodrome_data::change::mk_change(
            genesis,
            Vec::new(),
            AskEvent::asked(
                Ask::Forget {
                    fact: suzatary_memory::secretary::memory::FactId(7),
                },
                prodrome_data::literal::Datetime::new(2026, 12, 1, 9, 0, 0, 0).expect("an instant"),
                common::actor("ada"),
            ),
        )
        .expect("a change"),
    );
    let body = json!({ "objects": signed_by(&ask, &common::phone()) });
    live.post("asked", "/api/stores/asks/objects", &body)
        .expect(200, &[("/adopted", Len(2))]);
    let answers = || -> Vec<String> {
        objects(&live, "asks", "")["objects"]
            .as_array()
            .expect("objects")
            .iter()
            .filter_map(|o| o["literal"].as_str())
            .filter(|literal| literal.contains("AnsweredDeclined("))
            .map(str::to_owned)
            .collect()
    };
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
    while answers().is_empty() && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let answers = answers();
    assert_eq!(answers.len(), 1, "{answers:?}");
    text("the answer", &answers[0], [has("no standing fact")]);
}

/// The Inbox and the lines are no chain; a read says it holds their writes all the same, and not
/// one the box never saw.
#[test]
fn a_read_holds_the_writes_of_every_store() {
    let live = writing("stores-holds");
    let _ = answered(&live);
    let first_of = |store: &str| literals(&live, store).keys().next().expect("held").clone();
    let held = format!("{},{}", first_of("inbox"), first_of("lines"));
    let read = common::agent()
        .get(&format!("{}/api/tip", live.base))
        .header("x-suzatary-wrote", &format!("{held},{}", "0".repeat(64)))
        .call()
        .expect("the request completes");
    let holds = read
        .headers()
        .get("x-suzatary-holds")
        .expect("the answer says it");
    assert_eq!(holds.to_str().expect("text"), held);
}
