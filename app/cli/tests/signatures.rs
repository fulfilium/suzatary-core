//! Who wrote an object, over a real server (SPEC law 42): a device's objects are refused until a
//! trusted device's tap trusts its key, a revoked key's after, and what it signed before still
//! reads. Both "devices" post from one login, which is why a login cannot be what trusts a key.

use crate::common;
use common::scene::{Live, Reply, Want::Len, World, has, is, lacks, text};
use common::{Fakes, ada};

use std::sync::Arc;

use prodrome_dag::dag::Dag;
use prodrome_dag::sign::{Registrar, Secret};
use prodrome_data::event::{Envelope, Hash, canonical_envelope, seal_hash};
use prodrome_todo::event::mk_completed;
use serde_json::{Value, json};
use suzatary_cli::commands::device::{NodeFate, revoke_key};
use suzatary_inbox::secretary::inbox;
use suzatary_record::record::ChainEvent;
use suzatary_signatures::signatures::{BoxKeys, Enrolment, Trust};
use suzatary_store::store::Reads as _;

fn seed(byte: char) -> Secret {
    Secret::new(&byte.to_string().repeat(64)).expect("a seed")
}

/// The phone every scene trusts for Ada.
fn phone() -> Secret {
    seed('1')
}

fn keys() -> BoxKeys {
    BoxKeys::of(
        &seed('9').public(),
        &suzatary_base::capability::Secret::new("9".repeat(64)),
        &suzatary_base::capability::Secret::new("8".repeat(64)),
    )
    .expect("the deployment's keys")
}

/// A box that trusts the phone for Ada and a key for triage, rooted at [`keys`].
fn signing(tag: &str) -> World {
    World::ada(tag).rooted(
        keys(),
        vec![
            (common::actor("ada"), phone().public()),
            (common::actor("triage"), seed('8').public()),
        ],
    )
}

/// `key` revoked at the terminal.
fn revoke(live: &Live, key: &Secret) {
    suzatary_signatures::signatures::revoke(
        &live.fakes.chain,
        keys().root(),
        &common::actor("ada"),
        &key.public(),
    )
    .expect("revoked at the terminal");
}

/// `key` trusted at the terminal.
fn trust(live: &Live, key: &Secret) {
    suzatary_signatures::signatures::trust(
        &live.fakes.chain,
        keys().root(),
        &common::actor("ada"),
        &key.public(),
    )
    .expect("trusted at the terminal");
}

/// Ada's completion of `todo`, as `key` signs it: its name and the two prints a tab posts.
fn act(fakes: &Fakes, key: &Secret, todo: &str) -> (Hash, Vec<String>) {
    let at = prodrome_data::literal::Datetime::new(2026, 9, 2, 11, 0, 0, 0).expect("an instant");
    let change = common::written(
        &fakes.chain,
        mk_completed(todo, at, "ada", "").expect("an event"),
    );
    let name = seal_hash(&change);
    let signed: Envelope<ChainEvent> = Envelope::Signed(key.sign(&name));
    (
        name,
        vec![canonical_envelope(&change), canonical_envelope(&signed)],
    )
}

/// `prints` handed over as a tab posts them.
fn hand(live: &Live, prints: &[String]) -> Reply {
    live.post("objects", "/api/objects", &json!({ "objects": prints }))
}

/// A tap of card `index` by `key`, endorsing `new`: the status of the object the door took or
/// refused.
fn tap(live: &Live, index: u64, key: &Secret, new: &Secret) -> u16 {
    let history: Dag<ChainEvent> = live
        .fakes
        .chain
        .objects()
        .expect("reads")
        .into_iter()
        .collect();
    let added = Enrolment {
        actor: common::actor("ada"),
        key: new.public(),
    }
    .added(&history)
    .expect("a prodrome");
    let signed = key.sign(&seal_hash(&added));
    let default = suzatary_base::conversation_id::DEFAULT.as_str().to_owned();
    let url = format!(
        "{}/api/secretary/conversations/{default}/proposals/{index}/tap",
        live.base
    );
    let body = json!({
        "endorsement": {"key": signed.key.as_str(), "signature": signed.signature.as_str()}
    });
    common::status(&common::act_card_signed(&url, &body, key))
}

/// `new` asks to be trusted: the answer.
fn ask(live: &Live, new: &Secret) -> Reply {
    live.post_as(
        "ask",
        "/api/devices/ask",
        &json!({ "key": new.public().as_str() }),
        new,
    )
}

#[test]
fn a_new_device_is_refused_until_a_trusted_device_taps_its_card() {
    let (phone, new) = (phone(), seed('2'));
    let live = signing("signatures-enrol").start();

    // The trusted phone's act and its signature.
    hand(&live, &act(&live.fakes, &phone, "alpha").1).expect(200, &[("/adopted", Len(2))]);
    let (_, theirs) = act(&live.fakes, &new, "beta");
    hand(&live, &theirs).expect(
        200,
        &[
            ("/adopted", Len(0)),
            ("/refused/0/reason", has("not trusted")),
        ],
    );

    let body = json!({ "key": new.public().as_str() });
    live.post("an unsigned ask", "/api/devices/ask", &body)
        .expect(403, &[]);
    live.post_as(
        "an ask for a key the asker does not hold",
        "/api/devices/ask",
        &body,
        &phone,
    )
    .expect(403, &[]);
    let asked = ask(&live, &new).expect(200, &[]);
    let index = asked.body["proposed"].as_u64().expect("an index");

    assert_eq!(
        tap(&live, index, &new, &new),
        202,
        "a device cannot vouch for itself"
    );
    hand(&live, &theirs).expect(200, &[("/adopted", Len(0))]);
    assert_eq!(tap(&live, index, &phone, &new), 200);
    let written: Vec<Envelope<ChainEvent>> = live
        .fakes
        .chain
        .objects()
        .expect("reads")
        .into_iter()
        .map(|(_, object)| object)
        .collect();
    assert!(
        written
            .iter()
            .any(|object| matches!(object, Envelope::KeyAdded(added) if added.key == new.public())),
        "the tap wrote the key object"
    );
    hand(&live, &theirs).expect(200, &[("/adopted", Len(2))]);
}

#[test]
fn a_revoked_key_is_refused_and_its_earlier_objects_still_read() {
    let phone = phone();
    let live = signing("signatures-revoke").start();
    let (before, mine) = act(&live.fakes, &phone, "alpha");
    hand(&live, &mine).expect(200, &[("/adopted", Len(2))]);
    revoke(&live, &phone);
    hand(&live, &act(&live.fakes, &phone, "beta").1).expect(
        200,
        &[("/adopted", Len(0)), ("/refused/0/reason", has("revoked"))],
    );
    let history: Dag<ChainEvent> = live
        .fakes
        .chain
        .objects()
        .expect("reads")
        .into_iter()
        .collect();
    let trust = Trust::of(
        &history,
        &Registrar::Roots([keys().root().public()].into_iter().collect()),
    );
    assert!(trust.proves(&before), "what it signed before still reads");
}

fn revealing() -> String {
    let (body, _) = performed_body("held/reveal");
    format!(
        "/api/held/reveal?handle={}",
        body["handle"].as_str().expect("a handle")
    )
}

/// A signed read the box performs for a device is held to the same door: a revoked phone, an
/// unsigned request and an untrusted key are refused before any work, and the record keeps the
/// path without the handle.
#[test]
fn a_box_route_is_held_to_the_key_that_asked() {
    let phone = phone();
    let live = signing("signatures-requests").start();
    let accept = revealing();

    let passed = live.get_as("a trusted phone", &accept, &phone);
    assert_ne!(
        passed.status, 403,
        "a trusted phone passes the door: {}",
        passed.body
    );
    let recorded = live
        .requests
        .get(&common::get_named(
            &format!("{}{accept}", live.base),
            common::STAMPED,
            &phone.public(),
        ))
        .expect("the record reads")
        .expect("kept");
    assert_eq!(recorded.key, phone.public().as_str());
    assert_eq!(recorded.target, "/api/held/reveal");
    assert_eq!(recorded.actor, "ada");
    assert!(recorded.verifies());

    live.get("unsigned", &accept)
        .expect(403, &[("/error", has("no signature"))]);
    live.get_as("an untrusted key", &accept, &seed('3'))
        .expect(403, &[("/error", has("not trusted"))]);
    revoke(&live, &phone);
    live.get_as("a revoked key", &accept, &phone)
        .expect(410, &[("/error", has("revoked"))]);
}

/// A read signed by a revoked key is answered with the wipe, and nothing else is.
#[test]
fn a_read_signed_by_a_revoked_key_is_answered_with_the_wipe() {
    let phone = phone();
    let live = signing("signatures-revoked-read").start();
    live.get_as("before", "/api/fold", &phone).expect(200, &[]);
    revoke(&live, &phone);
    live.get_as("wiped", "/api/fold", &phone)
        .expect(
            410,
            &[("/error", has("revoked")), ("/error", has("deletes"))],
        )
        // A cached wipe would answer the new device the tab comes back as.
        .with_header("cache-control", "no-store")
        // The browser clears the HTTP cache the tab cannot reach.
        .with_header("clear-site-data", "\"cache\"");
    live.get("an unsigned read", "/api/fold").expect(200, &[]);
    live.get_as("a key nobody revoked", "/api/fold", &seed('3'))
        .expect(200, &[]);
}

/// The box holds a pairing code `code` for Ada, minted at the test clock's instant.
fn paired(live: &Live, code: &str) {
    use suzatary_signatures::signatures::{Code, Pairing, Pairings as _, Salt};
    let at = chrono::DateTime::parse_from_rfc3339(common::STAMPED)
        .expect("an instant")
        .with_timezone(&chrono::Utc);
    let minted = Pairing::minted(
        &Code::typed(code).expect("a code"),
        Salt([1; 32]),
        &common::actor("ada"),
        at,
    );
    live.pairings
        .rewrite(&mut |_| Some(minted.clone()))
        .expect("kept");
}

/// `key` types `code` as a pairing code.
fn typed(live: &Live, key: &Secret, code: &str) -> Reply {
    live.post_as("typed", "/api/devices/ask", &json!({ "code": code }), key)
}

/// THE FIRST DEVICE'S CODE: the device whose signed request carries the code the box printed is
/// trusted, its waiting card leaves the Inbox, and the code then trusts no other device; a wrong
/// try is counted and named, and nothing the box keeps of the request holds the code.
#[test]
fn a_pairing_code_trusts_the_one_device_that_typed_it() {
    let (new, other) = (seed('2'), seed('3'));
    let live = signing("signatures-pair").start();
    ask(&live, &new).expect(200, &[]);

    typed(&live, &new, "BCDF-GHJK").expect(403, &[("/error", has("No pairing code is waiting"))]);
    paired(&live, "BCDF-GHJK");
    typed(&live, &new, "ZZZZ-ZZZZ").expect(403, &[("/error", has("4 tries left"))]);
    typed(&live, &new, "not a code").expect(400, &[]); // malformed, and not counted
    live.post_unsigned(
        "an unsigned code",
        "/api/devices/ask",
        &json!({ "code": "BCDF-GHJK" }),
    )
    .expect(403, &[]);

    typed(&live, &new, "bcdf ghjk").expect(200, &[("/trusted", is(new.public().as_str()))]);
    // The paired device writes.
    hand(&live, &act(&live.fakes, &new, "beta").1).expect(200, &[("/adopted", Len(2))]);

    let cards = inbox::fold(&live.fakes.inbox).expect("reads");
    let waiting: Vec<_> = cards.objects().filter(|o| o.reading.performs()).collect();
    assert!(waiting.is_empty(), "its card left the Inbox: {waiting:?}");

    // A lost answer is asked again by the key the code trusted, and is answered as trusted.
    // Another print of the code: the same print again is a replay of the first refusal.
    typed(&live, &new, "BCDFGHJK").expect(200, &[("/trusted", is(new.public().as_str()))]);
    typed(&live, &other, "BCDF-GHJK").expect(403, &[("/error", has("already used"))]);
    // A used code trusts nobody else.
    hand(&live, &act(&live.fakes, &other, "gamma").1).expect(200, &[("/adopted", Len(0))]);

    let kept = std::fs::read_dir(common::requests_dir(live.port()))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| std::fs::read_to_string(entry.path()).ok())
        .collect::<String>();
    assert!(
        !kept.to_lowercase().contains("bcdf"),
        "no record holds the code"
    );
}

/// A revoked key that types a waiting code is refused in plain words, and the try spends
/// nothing: the code still takes its five tries, and another device then pairs with it.
#[test]
fn a_revoked_key_is_refused_a_code_and_spends_no_try() {
    let phone = phone();
    let live = signing("signatures-pair-revoked").start();
    revoke(&live, &phone);
    paired(&live, "BCDF-GHJK");
    typed(&live, &phone, "BCDF-GHJK").expect(403, &[("/error", has("was revoked"))]);
    let new = seed('2');
    // The revoked key's try was not counted.
    typed(&live, &new, "ZZZZ-ZZZZ").expect(403, &[("/error", has("4 tries left"))]);
    // The code was not spent.
    typed(&live, &new, "BCDF-GHJK").expect(200, &[]);
}

/// A key trusted at the terminal leaves no request behind: its waiting card is withdrawn, and
/// withdrawing again withdraws nothing.
#[test]
fn a_key_trusted_at_the_terminal_withdraws_its_card() {
    let new = seed('2');
    let live = signing("signatures-withdraw").start();
    ask(&live, &new).expect(200, &[]);
    let waiting = || {
        inbox::fold(&live.fakes.inbox)
            .expect("reads")
            .objects()
            .filter(|object| object.reading.performs())
            .count()
    };
    assert_eq!(waiting(), 1);
    let withdraw = || {
        suzatary_server::secretary::routes::withdraw_trusted(
            &live.fakes.inbox,
            &live.fakes.chain,
            &keys().root().public(),
            prodrome_data::literal::Datetime::new(2026, 9, 2, 12, 0, 0, 0).expect("an instant"),
        )
        .expect("withdrawn")
        .len()
    };
    assert_eq!(withdraw(), 0, "an untrusted key's card stays");
    trust(&live, &new);
    assert_eq!(withdraw(), 1);
    assert_eq!(waiting(), 0, "its card left the Inbox");
    assert_eq!(withdraw(), 0, "run again, it withdraws nothing");
}

/// Five wrong tries end a code, and the right one after them is refused in plain words.
#[test]
fn five_wrong_tries_end_a_pairing_code() {
    let live = signing("signatures-pair-tries").start();
    paired(&live, "BCDF-GHJK");
    let new = seed('2');
    // Each try differs: the same signed request again is a replay, answered from its record.
    for (wrong, left) in [
        ("ZZZZ-ZZZB", "4 tries left"),
        ("ZZZZ-ZZZC", "3 tries left"),
        ("ZZZZ-ZZZD", "2 tries left"),
        ("ZZZZ-ZZZF", "1 try left"),
    ] {
        typed(&live, &new, wrong).expect(403, &[("/error", has(left))]);
    }
    typed(&live, &new, "ZZZZ-ZZZG").expect(403, &[("/error", has("last try"))]);
    typed(&live, &new, "BCDF-GHJK").expect(403, &[("/error", has("no longer works"))]);
}

/// A key nobody trusts may ask, so asking is bounded: past three waiting device cards a new key
/// is refused until the owner answers them, while a key already waiting is answered its card.
#[test]
fn a_stray_key_cannot_flood_the_inbox_with_device_cards() {
    let live = signing("signatures-flood").start();
    for byte in ['2', '3', '4'] {
        ask(&live, &seed(byte)).expect(200, &[]);
    }
    ask(&live, &seed('5')).expect(429, &[]); // a fourth waits for the owner
    ask(&live, &seed('2')).expect(200, &[]); // a key already waiting is answered its card
}

fn replaying_model() -> common::FakeModel {
    common::FakeModel::saying([
        r#"{"say": "I will ask for the key.",
            "calls": [{"verb": "propose_act", "args": {
              "act": "secret",
              "name": "PLUGIN_FCM_GOOGLE",
              "why": "Notifications have been failing for want of a topic.",
              "sources": "todo:life/permitfiling"
            }}]}"#,
        r#"{"say": "Proposed. Tap it and type the key."}"#,
        r#"{"say": "one"}"#,
        r#"{"say": "two"}"#,
        r#"{"say": "three"}"#,
    ])
}

fn ntfy() -> suzatary_connect::settings::Settables {
    suzatary_connect::settings::Settables::derive(
        suzatary_io_model::model::TOKEN,
        None,
        &[suzatary_services::plugin::Manifest::of_nothing(
            "fcm",
            &["PLUGIN_FCM_GOOGLE"],
        )],
    )
}

/// A signing box over `model` whose settings take a grant into the recorder it returns.
fn replaying_with(tag: &str, model: common::FakeModel) -> (Live, Arc<common::SecretRecorder>) {
    let secrets = Arc::new(common::SecretRecorder::new());
    let writer = Arc::clone(&secrets);
    let live = signing(tag)
        .model(model)
        .served(move |server| {
            let settings = common::SettingsFixture::with_writer(writer as _);
            server.settings(common::SettingsFixture {
                live: suzatary_server::serve::Live {
                    settables: ntfy(),
                    ..settings.live
                },
                ..settings
            })
        })
        .start();
    (live, secrets)
}

fn replaying(tag: &str) -> (Live, Arc<common::SecretRecorder>) {
    replaying_with(tag, replaying_model())
}

/// A REQUEST IS PERFORMED ONCE: a signed read sent again with the same name is answered from its
/// record, marked as a replay, with the same status and a digest in place of the body.
#[test]
fn a_replayed_request_is_answered_from_its_record_and_performs_nothing() {
    use sha2::Digest as _;
    let (live, _) = replaying("signatures-replay");
    let path = revealing();
    let first = live
        .get_as(&path, &path, &phone())
        .without_header("x-suzatary-replayed") // a fresh request is performed
        .expect(200, &[]);
    live.get_as(&path, &path, &phone())
        .with_header("x-suzatary-replayed", "1")
        .expect(
            first.status,
            &[
                ("/type", is("NotKept")),
                (
                    "/sha256",
                    is(hex::encode(sha2::Sha256::digest(first.text.as_bytes()))),
                ),
            ],
        );
}

/// The same line handed over many times AT ONCE is taken once: each copy's receipt adopts it or
/// names it already held, and the turn is said once.
#[test]
fn a_line_handed_over_many_times_at_once_is_taken_once() {
    let (live, _) = replaying("signatures-race");
    let base = &live.base;
    let id = common::opened(base, "At once");
    let sealed = common::sealed(
        base,
        &id,
        &common::question(base, "only once", Vec::new(), Vec::new()),
    );
    let receipts: Vec<Value> = std::thread::scope(|scope| {
        let copies: Vec<_> = (0..8)
            .map(|_| scope.spawn(|| common::post_lines(base, &sealed.body)))
            .collect();
        copies
            .into_iter()
            .map(|copy| copy.join().expect("a copy"))
            .collect()
    });
    let statuses: Vec<&str> = receipts
        .iter()
        .map(|receipt| {
            let has = |list: &str| {
                receipt[list]
                    .as_array()
                    .is_some_and(|names| names.iter().any(|n| *n == sealed.name.to_hex()))
            };
            ["adopted", "already"]
                .into_iter()
                .find(|list| has(list))
                .unwrap_or("refused")
        })
        .collect();
    assert_eq!(
        statuses.iter().filter(|s| **s == "adopted").count(),
        1,
        "{receipts:?}"
    );
    assert!(!statuses.contains(&"refused"), "{receipts:?}");
    let reading = common::settled(base, &id);
    let said = reading["turns"]
        .as_array()
        .expect("turns")
        .iter()
        .filter(|turn| turn["text"] == "only once")
        .count();
    assert_eq!(said, 1, "said once: {statuses:?} {reading}");
}

const SECRET: &str = "sk-never-in-git-4d1f";
const MARKER: &str = "marker-unpushed-9c2e";
const KEPT: &str = "The car is on level four of the Elm garage";
const GONE: &str = "Ada moved to Oslo in September";

/// The requests a test sent: the digest of each body and the name each was recorded under.
#[derive(Default)]
struct Sent {
    digests: Vec<String>,
    requests: Vec<(String, u16, Hash)>,
}

impl Sent {
    fn send(&mut self, live: &Live, path: &str, body: &Value, key: &Secret) -> Reply {
        self.digests
            .push(suzatary_signatures::signatures::body_digest(
                &serde_json::to_vec(body).expect("JSON prints"),
            ));
        let answer = live.post_as(path, path, body, key);
        self.requests.push((
            path.to_owned(),
            answer.status,
            common::request_named(
                &format!("{}{path}", live.base),
                body,
                common::STAMPED,
                &key.public(),
            ),
        ));
        answer
    }

    /// A signed read of `path`, as the owner's phone signs it.
    fn get(&mut self, live: &Live, path: &str) -> Reply {
        self.digests
            .push(suzatary_signatures::signatures::body_digest(b""));
        let answer = live.get_as(path, path, &phone());
        self.requests.push((
            path.to_owned(),
            answer.status,
            common::get_named(
                &format!("{}{path}", live.base),
                common::STAMPED,
                &phone().public(),
            ),
        ));
        answer
    }

    /// A put of `bytes`, as the owner's phone signs it.
    fn put(&mut self, live: &Live, path: &str, bytes: &[u8]) -> Reply {
        self.digests
            .push(suzatary_signatures::signatures::body_digest(bytes));
        let answer = live.put(path, path, bytes);
        self.requests.push((
            path.to_owned(),
            answer.status,
            common::put_named(
                &format!("{}{path}", live.base),
                bytes,
                common::STAMPED,
                &common::phone().public(),
            ),
        ));
        answer
    }
}

fn performed_body(route: &str) -> (Value, Secret) {
    let body = match route
        .trim_start_matches("/api/")
        .trim_start_matches("{chain}/")
    {
        // A code typed by a device nobody trusts yet; none waits, so the box refuses it.
        "devices/ask" => {
            return (json!({ "code": "BCDF-GHJK" }), seed('7'));
        }
        // A report whose words are the marker: the record the box keeps holds no byte of it.
        "devices/report" => json!({
            "build": "abc1234",
            "app": { "type": "Spoke", "version": MARKER, "said": { "type": "Denied", "e": MARKER } },
            "at": "2026-12-14T06:10:00",
            "holding": {
                "kept": 0, "unmade": 1, "spelled": 0, "signed": 0, "sent": 0, "awaiting_trust": 0,
            },
            "unmade": [{
                "class": "unreadable", "store": "inbox", "since": "2026-12-14T05:50:00",
                "tries": 1, "error": MARKER,
            }],
        }),
        "held/reveal" => json!({
            "handle": suzatary_held::held_value::Handle::new(MARKER, 0).expect("a handle").print(),
        }),
        "author" => json!({ "add": {
            "body": MARKER, "category": "",
            "priority": { "how": "flat", "percent": 75 }, "rationale": SECRET,
        }}),
        // The rest read no body, and each request still signs the bytes it carries.
        _ => json!({ "said": MARKER }),
    };
    (body, phone())
}

fn provenance_only(dir: &std::path::Path, words: &[&str], digests: &[String]) {
    for entry in std::fs::read_dir(dir).expect("the records") {
        let path = entry.expect("an entry").path();
        let record = std::fs::read_to_string(&path).expect("a record");
        let where_ = path.display().to_string();
        for said in words {
            text(&where_, &record, [lacks(said)]);
        }
        for digest in digests {
            text(
                &format!("{where_}: a body's digest"),
                &record,
                [lacks(digest)],
            );
        }
        if path.extension().is_some_and(|ext| ext == "json") {
            let fields: Vec<String> = serde_json::from_str::<Value>(&record)
                .expect("JSON")
                .as_object()
                .expect("an object")
                .keys()
                .cloned()
                .collect();
            assert_eq!(
                fields,
                [
                    "actor",
                    "at",
                    "key",
                    "method",
                    "name",
                    "signature",
                    "status",
                    "target",
                    "wrote"
                ],
                "{where_}"
            );
        }
    }
}

fn private_model() -> common::FakeModel {
    common::FakeModel::saying([
        r#"{"say": "", "calls": [
                {"verb": "remember", "args": {"fact": "The car is on level four of the Elm garage", "kind": "owner"}},
                {"verb": "remember", "args": {"fact": "Ada moved to Oslo in September", "kind": "owner"}}]}"#,
        r#"{"say": "Noted."}"#,
        r#"{"say": "I will ask for the key.",
                "calls": [{"verb": "propose_act", "args": {
                  "act": "secret",
                  "name": "PLUGIN_FCM_GOOGLE",
                  "why": "Notifications have been failing for want of a topic.",
                  "sources": "todo:life/permitfiling"
                }}]}"#,
        r#"{"say": "Proposed."}"#,
        r#"{"say": "Fine."}"#,
    ])
}

/// THE PUSHED RECORD IS PROVENANCE ONLY: after every signed route is sent a body carrying a
/// secret's value or a marker, no pushed file holds a byte of any body, answer, digest or nonce,
/// no store holds the value, and each record holds exactly the provenance fields.
#[test]
fn a_pushed_request_record_holds_nothing_said_either_way() {
    let (live, _) = replaying_with("signatures-private", private_model());
    let base = &live.base;
    let mut sent = Sent::default();
    let remembered = common::opened(base, "Remember");
    let _ = common::say(base, &remembered, "remember both");
    common::settled(base, &remembered);
    let mut listed = 0;
    let handle = revealing().replace("/api/held/reveal?handle=", "");
    for line in include_str!("../../server/tests/surface.golden").lines() {
        let words: Vec<&str> = line.split_whitespace().collect();
        if line.starts_with('#')
            || words.len() != 4
            || !["GET", "POST", "PUT"].contains(&words[0])
            || words[3] == "-"
        {
            continue;
        }
        listed += 1;
        let route = words[1];
        let conversation = &remembered;
        let path = route
            .replace("{chain}", "life")
            .replace("{conversation}", conversation)
            .replace("{index}", "0")
            .replace("{id}", "1")
            .replace("{node}", &"0".repeat(64))
            .replace("{store}", "topics")
            .replace("{template}", "google");
        let answer = if words[0] == "PUT" {
            // A photo whose bytes carry a secret, put under the name they hash to.
            let file = [&[0xFF, 0xD8, 0xFF, 0xE0][..], SECRET.as_bytes()].concat();
            let at = route.replace(
                "{id}",
                suzatary_held::attachment::AttachmentId::of(&file).as_str(),
            );
            sent.put(&live, &at, &file)
        } else if words[0] == "GET" {
            sent.get(&live, &revealing())
        } else {
            let (body, key) = performed_body(route);
            sent.send(&live, &path, &body, &key)
        };
        // A body the route cannot read is refused before it performs, and leaves no record; every
        // body here is one it reads, so each route performs (its own 404 or 409 included).
        assert_ne!(answer.status, 400, "{path}: {}", answer.text);
    }

    assert!(listed >= 3, "the route list was read: {listed}");
    for ((path, status, name), digest) in sent.requests.iter().zip(&sent.digests) {
        let record = live
            .requests
            .get(name)
            .expect("reads")
            .unwrap_or_else(|| panic!("{path} was performed and not recorded"));
        assert_eq!(record.status, *status, "{path} is recorded with its status");
        // The record and the body sent do not name the request: only the nonce, which no record
        // holds, does.
        let named = |nonce: &str| {
            suzatary_signatures::signatures::request_name(
                &record.method,
                path,
                &record.at,
                nonce,
                digest,
                &record.key,
            )
        };
        assert_eq!(&named(common::NONCE), name, "{path}");
        assert_ne!(&named(""), name, "{path}: named without its nonce");
    }
    provenance_only(
        &common::requests_dir(live.port()),
        &[SECRET, MARKER, KEPT, GONE, common::NONCE, &handle],
        &sent.digests,
    );
    common::never_stored(&live.fakes.root, SECRET);
    for words in [SECRET, KEPT, MARKER] {
        common::never_stored(&common::answers_dir(live.port()), words);
    }
}

/// A request is stamped by its device, and one stamped far from the box's clock is refused, so a
/// capture kept past the window cannot be sent at all; one with no stamp or no nonce is unsigned.
#[test]
fn a_request_outside_the_window_or_unstamped_is_refused() {
    let phone = phone();
    let live = signing("signatures-window").start();
    let url = format!("{}/api/held/reveal?handle=held:YQ.0", live.base);
    // Whole seconds: a minute and a half past ten minutes is outside, as is one second past.
    for at in [
        "2026-09-02T12:11:00.000Z",
        "2026-09-02T11:49:00.000Z",
        "2026-09-02T12:10:01.000Z",
        "2026-09-02T14:10:30.000+02:00",
    ] {
        let mut late = common::get_signed_at(&url, &phone, at);
        assert_eq!(common::status(&late), 403, "{at}");
        text(
            at,
            common::body_json(&mut late)["error"]
                .as_str()
                .unwrap_or_default(),
            [has("minutes from the box's clock")],
        );
    }
    // Inside the window, read in UTC whatever the offset.
    let inside = common::get_signed_at(&url, &phone, "2026-09-02T14:10:00.000+02:00");
    assert_eq!(common::status(&inside), 200);

    let name = common::get_named(&url, common::STAMPED, &phone.public());
    let signed = phone.sign(&name);
    let send = |at: Option<&str>, nonce: Option<&str>| {
        let mut request = common::agent()
            .get(&url)
            .header("x-suzatary-key", signed.key.as_str())
            .header("x-suzatary-signature", signed.signature.as_str());
        if let Some(at) = at {
            request = request.header("x-suzatary-at", at);
        }
        if let Some(nonce) = nonce {
            request = request.header("x-suzatary-nonce", nonce);
        }
        common::status(&request.call().expect("the request completes"))
    };
    assert_eq!(send(None, Some(common::NONCE)), 403, "unstamped");
    assert_eq!(send(Some(common::STAMPED), None), 403, "no nonce");
    assert_eq!(
        send(Some(common::STAMPED), Some("0123")),
        400,
        "not a nonce"
    );
}

fn revoked(live: &Live, key: &Secret, whole_node: bool) -> (usize, NodeFate) {
    let chain: &dyn suzatary_store::store::Prodrome<ChainEvent> = &live.fakes.chain;
    revoke_key(
        &[("life", chain)],
        keys().root(),
        &std::collections::BTreeSet::from([common::actor("ada")]),
        &key.public(),
        &suzatary_io_chains::devices::Devices::open(live.fakes.root.join("devices")),
        &suzatary_io_local::nodes::Nodes::open(&live.fakes.root.join("nodes")),
        whole_node,
    )
    .expect("revokes")
}

/// `key` asks the box to keep a push token from its node, which a trusted write records.
fn registered(live: &Live, key: &Secret, token: &str) {
    // Any trusted write records the node its key asks from.
    live.get_as(token, "/api/held/reveal?handle=held:YQ.0", key)
        .expect(200, &[]);
    let ask = suzatary_stores::asks::Ask::Register {
        platform: suzatary_signatures::devices::Platform::Android,
        token: suzatary_signatures::devices::PushToken::new(token).expect("a token"),
    };
    assert!(common::box_asked_as(&live.base, ask, key).contains("AnsweredDone"));
}

const FOLD: &str = "/api/fold?limit=5";

/// Law: after the owner revokes a stolen phone's key, its node reads nothing. The old key is told
/// to wipe, any other is refused, the shell loads, and another node of the login still reads.
#[test]
fn a_revoked_device_s_node_reads_nothing_until_it_is_admitted_again() {
    let (live, _) = replaying("signatures-revoked-node");
    let phone = phone();
    registered(&live, &phone, "tok-stolen");
    let nodes = suzatary_io_local::nodes::Nodes::open(&live.fakes.root.join("nodes"));
    let elsewhere = common::node_at("100.64.0.9".parse().expect("an address"));
    nodes
        .refuse(&elsewhere, &seed('3').public())
        .expect("refuses");
    // Another node's refusal is its own.
    live.get("another node", FOLD).expect(200, &[]);

    let (dropped, fate) = revoked(&live, &phone, false);
    assert_eq!(dropped, 1, "the phone's token goes with its key");
    let node = common::node_at(common::v4());
    assert_eq!(fate, NodeFate::Refused(node.clone()));
    assert!(
        suzatary_signatures::signatures::trusted_for(
            &live.fakes.chain,
            &keys().root().public(),
            &phone.public()
        )
        .expect("reads")
        .is_empty(),
        "the key is revoked on the chain"
    );
    live.get_as("the old key", FOLD, &phone).expect(410, &[]);
    for path in [FOLD, "/api/chain", "/api/secretary/conversations"] {
        live.get(path, path).expect(403, &[]);
    }
    assert_ne!(live.get("the shell", "/").status, 403, "the shell loads");
    assert!(nodes.admit(&node).expect("admits"));
    live.get("admitted again", FOLD).expect(200, &[]);
}

/// Law: a trusted key's signed read records its node as a write does, so a phone that only ever
/// read is refused when its key is revoked.
#[test]
fn a_device_that_only_read_is_refused_by_its_node() {
    let (live, _) = replaying("signatures-read-node");
    live.get_as("a read", FOLD, &phone()).expect(200, &[]);
    let (_, fate) = revoked(&live, &phone(), false);
    assert_eq!(fate, NodeFate::Refused(common::node_at(common::v4())));
    live.get("after the revoke", FOLD).expect(403, &[]);
}

/// Law: revoking a stale key leaves its node admitted while another trusted key last asked from
/// it, and names that key; only `whole_node` refuses it then.
#[test]
fn a_stale_key_s_revoke_spares_a_live_key_s_node() {
    let (live, _) = replaying("signatures-stale-revoke");
    let (old, current) = (phone(), seed('3'));
    trust(&live, &current);
    registered(&live, &old, "tok-old");
    registered(&live, &current, "tok-live");
    let node = common::node_at(common::v4());
    let (_, fate) = revoked(&live, &old, false);
    assert_eq!(
        fate,
        NodeFate::Spared {
            node: node.clone(),
            live: vec![current.public()]
        }
    );
    live.get_as("the live key reads", FOLD, &current)
        .expect(200, &[]);
    let (_, fate) = revoked(&live, &current, true);
    assert_eq!(fate, NodeFate::Refused(node));
    live.get("the node", FOLD).expect(403, &[]);
    live.get_as("the first key still wipes", FOLD, &old)
        .expect(410, &[]);
}

/// A device that holds nothing still leaves which build its page runs, and when it said so.
#[test]
fn a_report_of_zeros_leaves_the_page_s_build() {
    let live = signing("signatures-page-build").start();
    let nodes = suzatary_io_local::nodes::Nodes::open(&live.fakes.root.join("nodes"));
    let key = common::phone();
    assert_eq!(nodes.page(&key.public()).expect("reads"), None);
    let zeros = json!({
        "build": "abc1234", "app": { "type": "Browser" }, "at": "2026-12-14T06:10:00",
        "holding": {
            "kept": 0, "unmade": 0, "spelled": 0, "signed": 0, "sent": 0, "awaiting_trust": 0,
        },
        "unmade": [],
    });
    live.post_as("the phone", "/api/devices/report", &zeros, &key)
        .expect(204, &[]);
    let page = nodes.page(&key.public()).expect("reads").expect("a page");
    assert_eq!(page.build.as_str(), "abc1234");
}

/// Law: the box's own node is never refused, whatever the node store holds.
#[test]
fn the_box_s_own_node_is_never_refused() {
    let whois = common::FakeWhois::new()
        .naming(common::v4(), ada())
        .this_box_at(common::v4());
    let fakes = Arc::new(Fakes::new("signatures-own-node").whois(whois));
    let root = fakes.root.clone();
    let deployment = common::deployment([ada()], [(ada(), common::actor("ada"))]);
    let base = common::start(fakes, deployment, vec![]);
    suzatary_io_local::nodes::Nodes::open(&root.join("nodes"))
        .refuse(&common::node_at(common::v4()), &seed('3').public())
        .expect("refuses");
    assert_eq!(common::status(&common::get(&format!("{base}{FOLD}"))), 200);
}
