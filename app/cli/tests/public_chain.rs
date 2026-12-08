//! A DEPLOYMENT THAT MOUNTS A PUBLIC CHAIN TAPS (`publicchaindoor`), a security boundary: on the
//! e2e fixture's box, where `roadmap` alone is public, a key is asked of the private chains alone
//! and no step writes a byte to the public store.

use crate::common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Output;

use prodrome_dag::sign::Secret;
use prodrome_data::event::seal_hash;

use crate::binary::{Serving, keyed_fixture};

fn seed(byte: char) -> Secret {
    Secret::new(&byte.to_string().repeat(64)).expect("a seed")
}

fn public_store(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    fn walk(dir: &Path, into: &mut BTreeMap<PathBuf, Vec<u8>>) {
        for entry in std::fs::read_dir(dir).expect("the store reads") {
            let path = entry.expect("an entry").path();
            if path.is_dir() {
                walk(&path, into);
            } else {
                let bytes = std::fs::read(&path).expect("a file reads");
                into.insert(path, bytes);
            }
        }
    }
    let mut files = BTreeMap::new();
    walk(&root.join("box/events-roadmap"), &mut files);
    files
}

fn device(root: &Path, args: &[&str]) -> String {
    let ran: Output = keyed_fixture(root)
        .arg("--instance")
        .arg(root.join("box/instance.toml"))
        .arg("device")
        .args(args)
        .output()
        .expect("the verb runs");
    assert!(
        ran.status.success(),
        "device {args:?}: {}{}",
        String::from_utf8_lossy(&ran.stdout),
        String::from_utf8_lossy(&ran.stderr)
    );
    String::from_utf8_lossy(&ran.stdout).into_owned()
}

/// The box's clock now, as a device stamps a request.
fn stamped() -> String {
    chrono::Utc::now()
        .format("%Y-%m-%dT%H:%M:%S%.3fZ")
        .to_string()
}

fn act(base: &str, path: &str, body: &serde_json::Value, key: &Secret) -> (u16, serde_json::Value) {
    let now = stamped();
    let mut answer = common::act_signed_at(&format!("{base}{path}"), body, key, &now);
    let status = common::status(&answer);
    (status, common::body_json(&mut answer))
}

/// A signed read of `path` as `key`.
fn reveal(base: &str, path: &str, key: &Secret) -> (u16, serde_json::Value) {
    let now = stamped();
    let mut answer = common::get_signed_at(&format!("{base}{path}"), key, &now);
    let status = common::status(&answer);
    (status, common::body_json(&mut answer))
}

/// `key`'s standing for the fixture's owner on each chain, as `device list` prints it.
fn listed(root: &Path, key: &Secret) -> Vec<(String, String)> {
    device(root, &["list"])
        .lines()
        .filter_map(|line| {
            let [chain, _, listed, standing] = line.split('\t').collect::<Vec<_>>()[..] else {
                return None;
            };
            (listed == key.public().as_str()).then(|| (chain.to_owned(), standing.to_owned()))
        })
        .collect()
}

#[test]
fn a_box_that_mounts_a_public_chain_performs_a_trusted_tap() {
    let root = suzatary_testkit::this_test().join("box-root");
    std::fs::create_dir_all(root.join("state")).expect("a directory");
    let built = keyed_fixture(&root)
        .args(["fixture-chain", "--root"])
        .arg(root.join("box"))
        .args(["--port", "0", "--repo"])
        .arg(&root)
        .env("SUZATARY_FIXTURE_NO_MAIL", "1")
        .output()
        .expect("the fixture runs");
    assert!(
        built.status.success(),
        "fixture-chain: {}",
        String::from_utf8_lossy(&built.stderr)
    );
    let public = public_store(&root);
    assert!(public.keys().any(|path| path.ends_with("charter.toml")));
    let untouched = |after: &str| {
        assert_eq!(
            public_store(&root),
            public,
            "the public store moved: {after}"
        );
    };

    device(&root, &["init"]);
    untouched("device init");
    let (phone, new, stranger) = (seed('1'), seed('2'), seed('3'));
    device(&root, &["trust", phone.public().as_str()]);
    untouched("device trust");
    let keyed = |standing: &str| {
        vec![
            ("life".to_owned(), standing.to_owned()),
            ("suzatary".to_owned(), standing.to_owned()),
        ]
    };
    assert_eq!(listed(&root, &phone), keyed("trusted"));
    untouched("device list");

    let serving = Serving::start(&root, &root.join("box/instance.toml"));
    let base = serving.base.clone();

    let (status, asked) = act(
        &base,
        "/api/devices/ask",
        &serde_json::json!({ "key": new.public().as_str() }),
        &new,
    );
    assert_eq!(status, 200, "{asked}");
    let index = asked["proposed"].as_u64().expect("an index");
    let life = suzatary_record::record::open(
        root.join("box/events"),
        prodrome_data::policy::Untrusted::none(),
    )
    .dag()
    .expect("life reads");
    let added = suzatary_signatures::signatures::Enrolment {
        actor: prodrome_data::event::Actor::new(suzatary_connect::cast::CAST.owner.actor)
            .expect("an actor"),
        key: new.public(),
    }
    .added(&life)
    .expect("a prodrome");
    let endorsed = phone.sign(&seal_hash(&added));
    let default = suzatary_base::conversation_id::DEFAULT.as_str().to_owned();
    let tapped = common::act_card_signed(
        &format!("{base}/api/secretary/conversations/{default}/proposals/{index}/tap"),
        &serde_json::json!({
            "endorsement": {"key": endorsed.key.as_str(), "signature": endorsed.signature.as_str()}
        }),
        &phone,
    );
    assert_eq!(common::status(&tapped), 200);
    assert_eq!(listed(&root, &new), keyed("trusted"));
    untouched("the trust card's tap");

    let asked = "/api/held/reveal?handle=held:bm90aGluZw.0";
    let (status, refused) = reveal(&base, asked, &stranger);
    assert_eq!(status, 403, "{refused}");
    let why = refused["error"].as_str().unwrap_or_default();
    assert!(why.contains("which is not trusted"), "{why}");

    device(&root, &["revoke", phone.public().as_str()]);
    untouched("device revoke");
    assert_eq!(listed(&root, &phone), keyed("revoked"));
    let (status, wiped) = reveal(&base, asked, &phone);
    assert_eq!(status, 410, "{wiped}");
    let why = wiped["error"].as_str().unwrap_or_default();
    assert!(why.contains("revoked") && why.contains("deletes"), "{why}");

    let log = serving.log();
    assert!(!log.contains("not every chain has adopted"), "{log}");
    untouched("the server's run");
}
