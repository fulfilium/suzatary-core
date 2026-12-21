//! Door 1 of a public store (decision `publictaskwords`), a security
//! boundary: a store whose charter says `public = true` takes no event that names a term of the
//! lists, a name of the deployment's own, a tailnet, a home path, an address, a telephone number
//! or a secret, and nothing at all while it cannot read the lists. The refusal names the field
//! and the rule's kind, never the words. From the box it takes no write by the in-app secretary,
//! and from anyone no signature object. A private store takes the same writes. The lists are
//! scratch ones written here, and every sample is cut in two so no line of this file holds one.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use suzatary_record::record::stored;

use prodrome_data::event::{Envelope, Hash, canonical_envelope, mk_sealed, seal_hash};
use prodrome_data::literal::Datetime;
use prodrome_data::policy::Untrusted;
use prodrome_term::fpl;
use prodrome_todo::event::mk_completed;
use suzatary_cli::commands::door::{Door, Opened};
use suzatary_cli::instance::Instance;
use suzatary_record::record::{GENESIS, MarkupSource, mk_authored, open};
use suzatary_store::store::append_to;
use suzatary_store::store::{Prodrome as _, Shut};

use crate::common::scene::{Want, has, lacks, refused, took};
use crate::todos::{a_chain, a_signing_instance, scratch, signing};

const SEED: &str = "9999999999999999999999999999999999999999999999999999999999999999";

fn a_box(name: &str, public: bool) -> (PathBuf, PathBuf) {
    let root = scratch(name);
    a_chain(&root);
    if public {
        std::fs::write(root.join("events/charter.toml"), "public = true\n").expect("a charter");
    }
    std::fs::create_dir_all(root.join("local")).expect("the box-local tier");
    std::fs::write(
        root.join("local/personal-terms.txt"),
        "# a comment\nzzperson\n",
    )
    .expect("terms");
    std::fs::write(root.join("local/context-terms.txt"), "zzcontext\n").expect("context");
    std::fs::write(root.join("FETCHER"), "zzfetch\n").expect("the box's name");
    std::fs::create_dir_all(root.join("scripts")).expect("scripts");
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/secret-rules.toml"),
        root.join("scripts/secret-rules.toml"),
    )
    .expect("the secret rules");
    let key = prodrome_dag::sign::Secret::new(SEED).expect("a seed");
    let instance = a_signing_instance(&root, &key.public());
    (root, instance)
}

fn held(root: &Path) -> BTreeSet<String> {
    std::fs::read_dir(root.join("events/objects"))
        .expect("the objects")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect()
}

/// `todo add id` with `fields` beside a cycle, which is what keeps a rationale, signed as the box.
fn todo_add(instance: &Path, id: &str, fields: &[&str]) -> std::process::Output {
    let args = [
        "todo",
        "add",
        id,
        "--recur-days",
        "30",
        "--from",
        "70",
        "--to",
        "30",
    ];
    signing(
        instance,
        &[&args[..], fields].concat(),
        &[
            (suzatary_signatures::signatures::BOX_KEY, SEED.to_owned()),
            (suzatary_signatures::signatures::AGENT_KEY, "8".repeat(64)),
        ],
    )
}

fn add(instance: &Path, id: &str, body: &str, rationale: &str) -> std::process::Output {
    todo_add(instance, id, &["--body", body, "--rationale", rationale])
}

fn waiting(instance: &Path, id: &str, on: &str) -> std::process::Output {
    todo_add(
        instance,
        id,
        &[
            "--body",
            "Mow",
            "--rationale",
            "A plain reason",
            "--waiting-on",
            on,
        ],
    )
}

/// The store at `root` still holds exactly the objects `before` names.
fn unmoved(root: &Path, before: &BTreeSet<String>) {
    assert_eq!(&held(root), before, "the store moved");
}

/// A public box refuses the write of `id` (a body and a rationale) saying all of `wants` and
/// holds nothing more after; a private box takes the same write.
fn refused_when_public<const N: usize>(
    (root, instance): (&Path, &Path),
    private: &Path,
    id: &str,
    (body, rationale): (&str, &str),
    wants: [Want; N],
) {
    let before = held(root);
    refused(id, &add(instance, id, body, rationale), wants);
    unmoved(root, &before);
    took(
        &format!("{id} on a private store"),
        &add(private, id, body, rationale),
    );
}

/// The first todo of a box, which later writes name.
fn first_todo(instance: &Path) {
    took(
        "first",
        &add(instance, "zzfirst", "Water the garden", "A plain reason"),
    );
}

fn a_door(name: &str) -> Door {
    let (root, path) = a_box(name, true);
    let instance = Instance::read(&path, &suzatary_cli::paths::Env::under(&root, &root))
        .expect("the instance reads");
    let chain = instance.chain(None).expect("life");
    let suzatary_cli::instance::Charted::Public(lists) = &chain.charter else {
        panic!("the box's chain is chartered public");
    };
    Door::of(
        lists.clone(),
        &chain.policy,
        Opened::AtTerminal,
        std::sync::Arc::new(crate::binary::typeset()),
    )
}

fn a_token() -> String {
    let mut state: u64 = 0x2545_F491_4F6C_DD1D;
    let alphabet = b"0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
    let noise: String = (0..36)
        .map(|_| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            char::from(alphabet[usize::try_from(state % 62).expect("small")])
        })
        .collect();
    format!("{}{noise}", concat!("gh", "p_"))
}

/// Each kind of hit is refused before the store holds it: the store's objects are the same
/// files after. The refusal names the field and the kind, and holds no word it matched. The
/// same write to a private store is taken.
#[test]
fn a_public_store_refuses_each_kind_of_hit_before_it_holds_it() {
    let token = a_token();
    let hits: [(&str, String, &str, &str); 7] = [
        (
            "term",
            "Ask zzperson about it".to_owned(),
            "names a term of the lists",
            "zzperson",
        ),
        (
            "name",
            "Ask the zzfetch box".to_owned(),
            "names a name of this deployment",
            "zzfetch",
        ),
        (
            "tailnet",
            concat!("Reach box.zztail.ts", ".net").to_owned(),
            "names a tailnet",
            "zztail",
        ),
        (
            "home",
            concat!("Notes in /ho", "me/zzuser/notes").to_owned(),
            "names a home path",
            "zzuser",
        ),
        (
            "address",
            concat!("Write to zz@", "zzdomain.org").to_owned(),
            "names an email address",
            "zzdomain",
        ),
        (
            "phone",
            concat!("Call +961 ", "3 123 456").to_owned(),
            "names a telephone number",
            "123 456",
        ),
        (
            "secret",
            format!("token = {token}"),
            "holds a secret",
            &token[4..],
        ),
    ];
    let (public, public_instance) = a_box("door-public", true);
    let (_, private_instance) = a_box("door-private", false);
    for (id, text, kind, word) in &hits {
        refused_when_public(
            (&public, &public_instance),
            &private_instance,
            &format!("zz{id}"),
            ("Water the garden", text),
            [has("field rationale"), has(kind), lacks(word)],
        );
    }

    let before = held(&public);
    let clean = add(
        &public_instance,
        "zzclean",
        "Water the garden",
        "A plain reason",
    );
    took("clean", &clean);
    let new: Vec<String> = held(&public).difference(&before).cloned().collect();
    assert_eq!(new.len(), 1, "one unsigned change, no signature: {new:?}");
}

/// The package's own gitleaks and rules judge a write to a public store, with nothing on `PATH`
/// and no rules under the code root: a binary installed as the flake installs it
/// (`suzatary_cli::stamp`) takes a clean write and refuses a secret.
#[test]
fn a_packaged_binary_judges_a_public_write_with_its_own_gitleaks() {
    let (root, instance) = a_box("door-packaged", true);
    std::fs::remove_file(root.join("scripts/secret-rules.toml")).expect("removed");
    let out = root.join("package");
    let exe = out.join("bin/suzatary");
    std::fs::create_dir_all(exe.parent().expect("bin")).expect("bin");
    suzatary_testkit::copy_program(Path::new(crate::binary::path()), &exe);
    let rules = out.join(suzatary_cli::stamp::SECRET_RULES);
    std::fs::create_dir_all(rules.parent().expect("share")).expect("share");
    std::fs::copy(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scripts/secret-rules.toml"),
        &rules,
    )
    .expect("the rules");
    let gitleaks = out.join(suzatary_cli::stamp::GITLEAKS);
    std::fs::create_dir_all(gitleaks.parent().expect("libexec")).expect("libexec");
    let found = std::env::split_paths(&std::env::var_os("PATH").expect("a PATH"))
        .map(|dir| dir.join("gitleaks"))
        .find(|candidate| candidate.is_file())
        .expect("gitleaks on the suite's PATH");
    std::os::unix::fs::symlink(found, &gitleaks).expect("the package's gitleaks");

    let packaged = |id: &str, rationale: &str| {
        crate::binary::run(&exe)
            .env("PATH", root.join("nothing"))
            .env("HOME", root.join("home"))
            .env(suzatary_signatures::signatures::BOX_KEY, SEED)
            .env(suzatary_signatures::signatures::AGENT_KEY, "8".repeat(64))
            .args(["--instance", &instance.to_string_lossy(), "todo", "add", id])
            .args(["--recur-days", "30", "--from", "70", "--to", "30"])
            .args(["--body", "Water the garden", "--rationale", rationale])
            .output()
            .expect("the package's binary runs")
    };
    let before = held(&root);
    let taken = packaged("zzclean", "A plain reason");
    took("taken", &taken);
    assert_eq!(held(&root).len(), before.len() + 1, "one change");
    let leaked = packaged("zzsecret", &format!("token = {}", a_token()));
    refused("zzsecret", &leaked, [has("holds a secret")]);
}

/// Door 1 judges a batch as it judges each event alone: the lists read once and gitleaks run
/// once give each event the verdict the store's per-event rule gives it, whatever the batch
/// holds around it.
#[test]
fn door_1_judges_a_batch_as_each_event_alone() {
    use proptest::prelude::*;
    let door = a_door("door-batch");
    let token = a_token();
    let texts = [
        "A plain reason".to_owned(),
        "Ask zzperson about it".to_owned(),
        "Ask the zzfetch box".to_owned(),
        concat!("Notes in /ho", "me/zzuser/notes").to_owned(),
        format!("token = {token}"),
        format!("first line\ntoken = {token}"),
        concat!("Reach box.zztail.ts", ".net").to_owned(),
    ];
    let event = |(actor, text): (usize, usize)| {
        suzatary_record::record::mk_authored(
            "zzbatch",
            prodrome_data::literal::Datetime::new(2026, 11, 15, 9, 0, 0, 0).expect("an instant"),
            ["ada", "assistant", "triage"][actor],
            "todo",
            prodrome_data::literal::Datetime::new(2026, 11, 15, 0, 0, 0, 0).expect("a day"),
            suzatary_record::record::MarkupSource::escaped("Water the garden"),
            prodrome_term::fpl::mk_flat(0.7).expect("a term"),
            vec![texts[text].clone()],
            "",
            suzatary_record::record::MarkupSource::empty(),
            None,
            Vec::new(),
            Vec::new(),
            "",
        )
        .expect("an event")
    };
    let mut runner = proptest::test_runner::TestRunner::new(ProptestConfig {
        cases: 12,
        ..ProptestConfig::default()
    });
    runner
        .run(
            &proptest::collection::vec((0..3usize, 0..texts.len()), 1..6),
            |picked| {
                let events: Vec<_> = picked.into_iter().map(event).collect();
                let all: Vec<&_> = events.iter().collect();
                let mut batch: Vec<_> = all.iter().map(|_| Ok(())).collect();
                door.judge(&all, &mut batch);
                let alone: Vec<_> = all
                    .iter()
                    .map(|one| {
                        let mut verdict = [Ok(())];
                        door.judge(&[one], &mut verdict);
                        let [verdict] = verdict;
                        verdict
                    })
                    .collect();
                prop_assert_eq!(batch, alone);
                Ok(())
            },
        )
        .expect("the law holds");
}

/// Door 1 reads what a markup field draws, in both forms a renderer publishes: a body that builds
/// a listed word from parts, in its text or in an attribute, is refused, naming the field and
/// saying it is the drawn text, never the word; the same write to a private store is taken. A
/// body whose source names the word is refused once, for its source.
#[test]
fn a_public_store_reads_what_a_markup_field_draws() {
    let (public, public_instance) = a_box("door-drawn", true);
    let (_, private_instance) = a_box("door-drawn-private", false);
    for (id, body) in [
        ("zzbuilt", r#"Ask #("zz" + "per" + "son") about it"#),
        ("zzjoined", "Ask *zz*_person_ about it"),
        (
            "zzlinked",
            r#"Ask #link("https://zz" + "person.test")[them]"#,
        ),
    ] {
        refused_when_public(
            (&public, &public_instance),
            &private_instance,
            id,
            (body, "A plain reason"),
            [
                has("field body, as drawn, names a term of the lists"),
                lacks("zzperson"),
            ],
        );
    }

    let taken = add(
        &public_instance,
        "zzsource",
        "Ask zzperson about it",
        "A plain reason",
    );
    let said = refused(
        "zzsource",
        &taken,
        [
            has("field body names a term of the lists"),
            lacks("as drawn"),
            lacks("zzperson"),
        ],
    );
    assert_eq!(
        said.matches("a public store holds no event").count(),
        1,
        "one finding: {said}"
    );

    let clean = add(
        &public_instance,
        "zzclean",
        "Water the *garden*",
        "A plain reason",
    );
    took("clean", &clean);
}

/// A renderer of a public store publishes of a markup field what door 1 read of it, and nothing
/// the field draws only where it can see the page: each body (and detail) below builds a listed
/// word from parts when it sees a heading, the heading counter, its place, the page's links, or a
/// state or counter the other field sets. Door 1 reads each field alone, where it draws no such
/// word, and takes it; `prodrome pages` then publishes no page that holds the word.
#[test]
fn a_page_publishes_of_a_field_only_what_door_1_read() {
    let word = r#"#("zz" + "per" + "son")"#;
    let (root, instance) = a_box("door-page", true);
    let seen = |condition: &str| format!("Sort the shed #context if {condition} [{word}]");
    let fields: [(String, String); 6] = [
        (seen("query(heading).len() > 0"), String::new()),
        (seen("counter(heading).get().first() > 0"), String::new()),
        (
            seen("query(selector(heading).before(here())).len() > 0"),
            String::new(),
        ),
        (seen("query(link).len() > 0"), String::new()),
        (
            format!(r#"Sort the shed #state("zzshared").update([{word}])"#),
            r#"#context state("zzshared", none).get()"#.to_owned(),
        ),
        (
            r#"Sort the shed #counter("zzshared").step()"#.to_owned(),
            format!(r#"#context if counter("zzshared").get().first() > 0 [{word}]"#),
        ),
    ];
    for (n, (body, detail)) in fields.iter().enumerate() {
        let id = format!("zzshed{n}");
        let wrote = todo_add(
            &instance,
            &id,
            &[
                "--body",
                body,
                "--detail",
                detail,
                "--rationale",
                "A plain reason",
            ],
        );
        took(&id, &wrote);
    }
    let site = root.join("site");
    let paged = crate::binary::suzatary()
        .args(["prodrome", "pages", "--store"])
        .arg(root.join("events"))
        .args(["--at", "2030-01-01", "--into"])
        .arg(&site)
        .output()
        .expect("the binary runs");
    took("paged", &paged);
    let leaked: Vec<usize> = (0..fields.len())
        .filter(|n| {
            let page = std::fs::read_to_string(site.join(format!("todo/zzshed{n}.html")))
                .expect("the todo's page");
            assert!(page.contains("Sort the shed"), "zzshed{n}: {page}");
            page.contains("zzperson")
        })
        .collect();
    assert!(
        leaked.is_empty(),
        "these publish a word door 1 never read: {leaked:?}"
    );
}

/// A public store holds no markup a renderer cannot draw: a body that does not compile in the
/// closed world, or loops past its CPU limit, is refused with typst's message and the field; a
/// message that would print a listed word is withheld and named as such.
#[test]
fn a_public_store_refuses_a_markup_field_that_does_not_draw() {
    let door = a_door("door-undrawn");
    let at = prodrome_data::literal::Datetime::new(2026, 11, 15, 9, 0, 0, 0).expect("an instant");
    let event = |body: &str, detail: &str| {
        suzatary_record::record::mk_authored(
            "zzundrawn",
            at,
            "ada",
            "todo",
            at,
            suzatary_record::record::MarkupSource::from_chain(body),
            prodrome_term::fpl::mk_flat(0.7).expect("a term"),
            Vec::new(),
            "",
            suzatary_record::record::MarkupSource::from_chain(detail),
            None,
            Vec::new(),
            Vec::new(),
            "",
        )
        .expect("an event")
    };
    let judged = |body: &str, detail: &str| {
        let mut verdict = [Ok(())];
        door.judge(&[&event(body, detail)], &mut verdict);
        let [verdict] = verdict;
        verdict
    };
    let refusal = |body: &str, detail: &str| match judged(body, detail) {
        Err(Shut::Refused(said)) => said,
        other => panic!("{body}: {other:?}"),
    };
    for (body, detail, field, says) in [
        (
            "Water the garden",
            "#nosuchthing",
            "detail",
            "unknown variable: nosuchthing",
        ),
        ("Water the #garden", "", "body", "unknown variable: garden"),
        (
            r#"Water #link("javascript:void(0)")[it]"#,
            "",
            "body",
            "its render carries a URL that does not navigate",
        ),
        (
            "#for i in range(100000) { for j in range(100000) {} }",
            "",
            "body",
            "did not finish compiling",
        ),
    ] {
        let said = refusal(body, detail);
        assert!(
            said.contains(&format!("field {field} does not draw in the closed world"))
                && said.contains(says),
            "{body}: {said}"
        );
    }
    let refused = refusal(r#"#panic("zz" + "person")"#, "");
    assert!(
        refused.contains(
            "field body does not draw, and typst's message about it names a term of the lists"
        ),
        "{refused}"
    );
    assert!(
        !refused.contains("zzperson"),
        "the refusal holds the word: {refused}"
    );
    assert_eq!(judged("Water the *garden*", "- one\n- two"), Ok(()));
}

/// The lists are read at each write and only a deployment's machine holds them: where one cannot
/// be read, the public store takes nothing and says why; a private one never reads them.
#[test]
fn a_public_store_takes_nothing_while_it_cannot_read_the_lists() {
    for (name, public) in [("door-unlisted", true), ("door-unlisted-private", false)] {
        let (root, instance) = a_box(name, public);
        std::fs::remove_file(root.join("local/context-terms.txt")).expect("removed");
        let before = held(&root);
        let wrote = add(&instance, "zzplain", "Water the garden", "A plain reason");
        if public {
            refused("unread", &wrote, [has("context-terms.txt cannot be read")]);
            unmoved(&root, &before);
        } else {
            took("private", &wrote);
        }
    }
}

/// From the box, `assistant` is the in-app secretary, and a public store refuses its write; at
/// the terminal it is the main session, whose write is taken. No signature object is held,
/// whoever offers it.
#[test]
fn a_public_store_refuses_the_secretary_and_every_signature() {
    let (root, path) = a_box("door-writers", true);
    let instance = Instance::read(&path, &suzatary_cli::paths::Env::under(&root, &root))
        .expect("the instance reads");
    let chain = instance.chain(None).expect("life");
    let signers = instance.signers();
    let as_owner = prodrome_data::event::Actor::new("ada").expect("an actor");
    let at = prodrome_data::literal::Datetime::new(2026, 11, 15, 9, 0, 0, 0).expect("an instant");
    let done = || mk_completed("parkingpermit", at, "assistant", "").expect("an event");

    let before = held(&root);
    let by_the_box = Instance::writer_of(chain, &signers, &as_owner, Opened::ByTheBox);
    let refused = by_the_box
        .append(stored(done()))
        .expect_err("the secretary's write was taken");
    assert!(refused.to_string().contains("refuses it"), "{refused}");
    unmoved(&root, &before);

    let key = prodrome_dag::sign::Secret::new(SEED).expect("a seed");
    let first = before.iter().next().expect("a begun chain");
    let signed = Envelope::<suzatary_record::record::TodoEvent>::Signed(
        key.sign(&prodrome_data::event::Hash::new(first.trim_end_matches(".py")).expect("a name")),
    );
    let refused = by_the_box
        .accept(&[(seal_hash(&signed), canonical_envelope(&signed))])
        .expect_err("a signature was taken");
    assert!(refused.to_string().contains("holds no Signed"), "{refused}");
    unmoved(&root, &before);

    Instance::writer_of(chain, &signers, &as_owner, Opened::AtTerminal)
        .append(stored(done()))
        .expect("the main session's write is taken");
    assert_eq!(held(&root).len(), before.len() + 1, "one unsigned change");
}

/// The name `todo show` prints for `reference`.
fn todo_name(instance: &Path, reference: &str) -> String {
    let shown = signing(instance, &["todo", "show", "--json", reference], &[]);
    took("shown", &shown);
    let shown: serde_json::Value =
        serde_json::from_slice(&shown.stdout).expect("todo show prints JSON");
    shown["name"].as_str().expect("its name").to_owned()
}

/// The private chain `home`, holding `hometask`, added to the box at `root`.
fn a_private_chain(root: &Path, instance: &Path) {
    let private = suzatary_record::record::open(
        root.join("events-home"),
        prodrome_data::policy::Untrusted::none(),
    );
    suzatary_store::store::append_to(
        &private,
        suzatary_record::record::GENESIS,
        stored(crate::follows::task("hometask", 0.5, "")),
    )
    .expect("appends");
    declare_chain(instance, "home");
}

/// The instance names the chain `name`, kept in `events-<name>`.
fn declare_chain(instance: &Path, name: &str) {
    let text = std::fs::read_to_string(instance).expect("the instance");
    std::fs::write(
        instance,
        format!(
            "{text}\n[[chains]]\nname = \"{name}\"\nevents = \"events-{name}\"\n\
             untrusted = []\nactors = [\"ada\"]\nowner = \"ada\"\n"
        ),
    )
    .expect("the instance");
}

/// A public store names a todo by its store's genesis, never by a chain name of this deployment
/// and never a task of a private chain, by either name. A chain name of a store anyone reads is
/// refused with the whole name by genesis to write instead, which `todo show` prints and the store
/// then takes; one of a private chain is refused with no name to write, and so is a private
/// chain's genesis. A private store takes every one of them.
#[test]
fn a_public_store_refuses_a_chain_name_and_says_the_genesis_form() {
    for (name, public) in [("door-named", true), ("door-named-private", false)] {
        let (root, instance) = a_box(name, public);
        a_private_chain(&root, &instance);
        first_todo(&instance);
        let life = todo_name(&instance, "todo:life/zzfirst");
        assert_eq!(
            todo_name(&instance, &life),
            life,
            "shown by its name, it names itself"
        );
        let home = todo_name(&instance, "todo:home/hometask");
        let before = held(&root);
        let private = "names no task of a private chain".to_owned();
        for (id, on, said) in [
            (
                "zzlocal",
                "todo:life/zzfirst".to_owned(),
                format!("write {life} instead"),
            ),
            ("zzhome", "todo:home/hometask".to_owned(), private.clone()),
            ("zzhomeg", home.clone(), private.clone()),
            (
                "zzhomes",
                format!("todo:+{}/hometask", &home[6..14]),
                private.clone(),
            ),
        ] {
            let wrote = waiting(&instance, id, &on);
            if public {
                let stderr = refused(&on, &wrote, [has(&said), has("rewrite the field")]);
                // A refusal may repeat what the writer wrote, never say what they did not.
                assert!(
                    on.contains(&home[6..18]) || !stderr.contains(&home[6..18]),
                    "a private genesis was said: {stderr}"
                );
                unmoved(&root, &before);
            } else {
                took(&on, &wrote);
            }
        }
        took("global", &waiting(&instance, "zzglobal", &life));
    }
}

/// A short international number is refused with the phone layer's sentence in a free-text wait, in
/// a body, and written as a name by a genesis no store of this deployment begins.
#[test]
fn a_public_store_refuses_a_number_in_a_wait_a_body_and_an_unheld_name() {
    let (root, instance) = a_box("door-phone", true);
    first_todo(&instance);
    let before = held(&root);
    for wrote in [
        waiting(&instance, "zzprose", concat!("Call +961 ", "3 123 456")),
        waiting(&instance, "zzdressed", concat!("todo:+961312", "3456/x")),
        add(
            &instance,
            "zzbody",
            concat!("Call +961 ", "3 123 456"),
            "A plain reason",
        ),
    ] {
        refused("a number", &wrote, [has("names a telephone number")]);
    }
    unmoved(&root, &before);
}

/// A name by the genesis of a store the deployment holds is taken however many decimal digits
/// that genesis begins with, written in a wait or drawn by a body whose source names nothing;
/// the same texts are refused while the deployment does not hold that store.
#[test]
fn a_public_store_takes_a_name_by_a_held_genesis_that_begins_with_digits() {
    let (root, instance) = a_box("door-digits", true);
    first_todo(&instance);
    // A store laid so its genesis begins with twelve decimal digits, the first not 0 or 1.
    let (genesis, hash) = (0u64..1 << 20)
        .map(|n| {
            let genesis: Envelope<suzatary_record::record::ChainEvent> = Envelope::Genesis(
                prodrome_data::genesis::mk_genesis(
                    suzatary_record::record::GENESIS,
                    &format!("{n:032x}"),
                )
                .expect("a genesis"),
            );
            let hash = seal_hash(&genesis).to_hex();
            (genesis, hash)
        })
        .find(|(_, hash)| {
            hash.as_bytes()[..12].iter().all(u8::is_ascii_digit) && hash.as_bytes()[0] >= b'2'
        })
        .expect("a genesis of digits");
    let wait = format!("todo:+{}/sharedtask", &hash[..12]);
    let drawn = format!("#(\"todo:+\" + \"{}\" + \"/sharedtask\")", &hash[..12]);
    let write = |id: &str, in_wait: bool| {
        if in_wait {
            waiting(&instance, id, &wait)
        } else {
            add(&instance, id, &drawn, "A plain reason")
        }
    };
    let before = held(&root);
    for (id, in_wait) in [("zzwait", true), ("zzdrawn", false)] {
        let taken = write(id, in_wait);
        refused(id, &taken, [has("names a telephone number")]);
    }
    unmoved(&root, &before);
    let shared = root.join("events-shared");
    std::fs::create_dir_all(shared.join("objects")).expect("the store");
    std::fs::write(shared.join("charter.toml"), "public = true\n").expect("a charter");
    std::fs::write(
        shared.join("objects").join(format!("{hash}.py")),
        canonical_envelope(&genesis),
    )
    .expect("its genesis");
    declare_chain(&instance, "shared");
    for (id, in_wait) in [("zzwait", true), ("zzdrawn", false)] {
        took(id, &write(id, in_wait));
    }
}

/// Where a chain of the deployment does not read, door 1 cannot tell whether a todo a write names
/// is one of it, so it takes no write that names a todo, a rightful name by genesis included,
/// and says which chain did not read; a write that names no todo is still taken.
#[test]
fn a_public_store_takes_no_name_while_a_chain_of_the_deployment_does_not_read() {
    let (root, instance) = a_box("door-unread-chain", true);
    a_private_chain(&root, &instance);
    first_todo(&instance);
    let life = todo_name(&instance, "todo:life/zzfirst");
    // A second genesis: a chain is one prodrome, so it no longer reads.
    let second: Envelope<suzatary_record::record::ChainEvent> = Envelope::Genesis(
        prodrome_data::genesis::mk_genesis("todos", &"1".repeat(32)).expect("a genesis"),
    );
    std::fs::write(
        root.join("events-home/objects")
            .join(format!("{}.py", seal_hash(&second).to_hex())),
        canonical_envelope(&second),
    )
    .expect("a second genesis");
    let before = held(&root);
    let named = waiting(&instance, "zznamed", &life);
    refused("named", &named, [has("the chain home does not read")]);
    unmoved(&root, &before);
    took("plain", &waiting(&instance, "zzplain", "Ada"));
}

fn authored_event(id: &str, kind: &str, level: f64) -> suzatary_record::record::ChainEvent {
    let day = Datetime::new(2026, 9, 1, 9, 0, 0, 0).expect("a real instant");
    let record = mk_authored(
        id,
        day,
        "ada",
        kind,
        day,
        MarkupSource::escaped("A title"),
        fpl::mk_flat(level).expect("a term"),
        vec!["a reason".to_owned()],
        "",
        MarkupSource::empty(),
        None,
        Vec::new(),
        Vec::new(),
        "",
    )
    .expect("valid");
    stored(record)
}

fn appended(root: &Path, id: &str, kind: &str, level: f64) {
    let events = open(root.join("events"), Untrusted::none());
    append_to(&events, GENESIS, authored_event(id, kind, level)).expect("appends");
}

/// A legacy object: sealed after `prev`, in no genesis.
fn sealed(root: &Path, prev: Option<Hash>, id: &str, kind: &str, level: f64) -> Hash {
    sealed_event(root, prev, authored_event(id, kind, level))
}

fn sealed_event(
    root: &Path,
    prev: Option<Hash>,
    event: suzatary_record::record::ChainEvent,
) -> Hash {
    let object: Envelope<suzatary_record::record::ChainEvent> = mk_sealed(prev, event);
    let name = seal_hash(&object);
    std::fs::write(
        root.join("events/objects")
            .join(format!("{}.py", name.to_hex())),
        canonical_envelope(&object),
    )
    .expect("an object");
    name
}

/// Completing a todo that certainly moves a situation writes the level in a public store.
#[test]
fn done_writes_the_level_it_moves_in_a_public_store() {
    let (root, instance) = a_box("door-done-level", true);
    appended(&root, "zzsituation", "situation", 0.3);
    appended(&root, "zzaction", "todo", 0.75);
    crate::todos::appended(
        &root,
        "events",
        crate::todos::moving("zzaction", "zzsituation"),
    );
    done_moves_the_situation(&instance);
}

/// A legacy store holds no genesis among its nodes, so the todo is named by the chain's home, as
/// `todo show` names it.
#[test]
fn done_writes_the_level_it_moves_in_a_legacy_store() {
    let (root, instance) = a_box("door-done-legacy", true);
    for name in held(&root) {
        std::fs::remove_file(root.join("events/objects").join(name)).expect("an object goes");
    }
    let situation = sealed(&root, None, "zzsituation", "situation", 0.3);
    let action = sealed(&root, Some(situation), "zzaction", "todo", 0.75);
    sealed_event(
        &root,
        Some(action),
        stored(crate::todos::moving("zzaction", "zzsituation")),
    );
    done_moves_the_situation(&instance);
}

fn done_moves_the_situation(instance: &Path) {
    let keys = [(suzatary_signatures::signatures::BOX_KEY, SEED.to_owned())];
    let run = |args: &[&str]| took(args[1], &signing(instance, args, &keys));
    run(&["todo", "done", "zzaction"]);
    let shown = signing(instance, &["todo", "show", "--json", "zzsituation"], &keys);
    took("show", &shown);
    let said = String::from_utf8_lossy(&shown.stdout);
    assert!(
        said.contains(r#""reading":{"type":"Level","level":"90.00%"}"#),
        "the level was not written: {said}"
    );
    assert!(
        said.contains("todo:+") && said.contains("/zzaction"),
        "{said}"
    );
}

/// The Prodrome's migration writes unsigned objects, which a chain with keyed actors refuses: the
/// core's verb signs them, so the chain still verifies and no effects stay in force. A cost move
/// is refused, and with `--drop-costs` it leaves in the same write, so only the target is linked.
#[test]
fn migrate_links_signs_what_it_writes() {
    let (root, instance) = a_box("migrate-links", false);
    appended(&root, "zzsituation", "situation", 0.3);
    appended(&root, "zzaction", "todo", 0.75);
    crate::todos::appended(
        &root,
        "events",
        crate::todos::moving("zzaction", "zzsituation"),
    );
    appended(&root, "zzcost", "todo", 0.75);
    crate::todos::appended(
        &root,
        "events",
        crate::todos::costing("zzcost", "zzsituation"),
    );
    let keys = [
        (suzatary_signatures::signatures::BOX_KEY, SEED.to_owned()),
        (suzatary_signatures::signatures::AGENT_KEY, "8".repeat(64)),
    ];
    let refused = signing(
        &instance,
        &["todos", "migrate-links", "--chain", "life"],
        &keys,
    );
    assert!(!refused.status.success(), "a cost move was migrated");
    let migrated = signing(
        &instance,
        &["todos", "migrate-links", "--chain", "life", "--drop-costs"],
        &keys,
    );
    took("migrate-links", &migrated);
    let said = String::from_utf8_lossy(&migrated.stdout);
    assert!(said.contains("effects in force after 0"), "{said}");
    assert!(said.contains("cost moves dropped 1"), "{said}");
    assert!(said.contains("todos linked after 1"), "{said}");
    took("verify", &signing(&instance, &["verify"], &keys));
}

/// A keyed chain that was migrated takes a todo's own percent from `todo update --percent`: a todo
/// with no deadline reads the percent, and one with a deadline keeps its deadline.
#[test]
fn percent_signs_a_todos_own_price() {
    let (root, instance) = a_box("own-percent", false);
    appended(&root, "zzsituation", "situation", 0.3);
    for id in ["zzopen", "zzdue"] {
        appended(&root, id, "todo", 0.75);
    }
    crate::todos::appended(
        &root,
        "events",
        crate::todos::moving("zzopen", "zzsituation"),
    );
    let keys = [
        (suzatary_signatures::signatures::BOX_KEY, SEED.to_owned()),
        (suzatary_signatures::signatures::AGENT_KEY, "8".repeat(64)),
    ];
    let run = |args: &[&str]| took(args[1], &signing(&instance, args, &keys));
    run(&["todos", "migrate-links", "--chain", "life"]);
    run(&["todo", "update", "zzdue", "--due", "2027-01-20"]);
    for id in ["zzopen", "zzdue"] {
        run(&[
            "todo",
            "update",
            id,
            "--percent",
            "20",
            "--rationale",
            "A filing with a cost.",
        ]);
    }
    took("verify", &signing(&instance, &["verify"], &keys));
    let shown = |id: &str| {
        let output = signing(&instance, &["todo", "show", "--json", id], &keys);
        took("show", &output);
        String::from_utf8_lossy(&output.stdout).into_owned()
    };
    let open = shown("zzopen");
    assert!(
        open.contains(r#""priority":{"type":"Percent","percent":"20.00%"}"#),
        "{open}"
    );
    let due = shown("zzdue");
    assert!(due.contains(r#""moves":[["due 2027-01-20"]]"#), "{due}");
    assert!(!due.contains(r#""percent":"20.00%""#), "{due}");
}
