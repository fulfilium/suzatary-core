//! `suzatary migrate-stores` over one conversation that holds every change its map makes: a
//! retired line, an opening with no kind, a model turn with no carry, and an `Again` that names
//! its question by the question's name. A name one line holds of another is the part of the map
//! that is not a field move: it must follow the line it names, which the migration renames.

use prodrome_data::event::{Actor, Hash};
use prodrome_data::literal::Datetime;
use suzatary_base::conversation_id::ConversationId;
use suzatary_cli::commands::migrate_stores::migrate;
use suzatary_cli::instance::Instance;
use suzatary_conversations::secretary::model::Turn;
use suzatary_conversations::secretary::store::{Entry, Rewind};
use suzatary_io_chains::conversations::ConversationStores;
use suzatary_lines::secretary::line_event::LineEvent;
use suzatary_lines::secretary::line_shape::LineShape;
use suzatary_lines::secretary::transcript;
use suzatary_memory::secretary::carried::Carried;
use suzatary_memory::secretary::line_words::LineWords;
use suzatary_memory::secretary::locked_text::TextKey;
use suzatary_store::store::{Doc as _, Prodrome as _};

use crate::secretary_cli::{fresh_instance, kept_keys, read_lines};

fn at(minute: u32) -> Datetime {
    Datetime::new(2026, 12, 16, 9, minute, 0, 0).expect("an instant")
}

/// The line kept with its keys and appended: its name.
fn append(stores: &ConversationStores, (line, keys): (LineEvent, Vec<TextKey>)) -> Hash {
    for key in &keys {
        stores.keys.set(&key.name(), key).expect("kept");
    }
    stores.lines.append(line).expect("appended")
}

/// The lines as a box before the migration wrote them, by name in the order written: an opening
/// with no kind, a retired line, a question, an answer with no carry, and the question asked again.
fn written(instance: &Instance, id: &ConversationId) -> Vec<Hash> {
    let stores = instance.conversation_stores();
    let actor = Actor::new("assistant").expect("an actor");
    let entropy = suzatary_lines::nothing::Counting::default();
    let shaped = |minute: u32, held: u32, shape: LineShape, words: &[LineWords]| {
        LineEvent::sealed_as(
            id.clone(),
            at(minute),
            actor.clone(),
            held,
            shape,
            words,
            &entropy,
        )
        .expect("a line")
    };
    let said = |minute: u32, held: u32, turn: Turn| {
        let entry = Entry::Said {
            at: at(minute),
            turn,
            by: None,
        };
        LineEvent::older(id.clone(), actor.clone(), held, &entry, &entropy).expect("a line")
    };
    let title = [LineWords::Title {
        title: "Lease".to_owned(),
    }];
    let question = Turn::Person {
        text: "when is the lease due".to_owned(),
        references: Vec::new(),
        attachments: Vec::new(),
    };
    let answer = Turn::Model {
        text: "On the first".to_owned(),
        calls: Vec::new(),
    };
    let opened = LineShape::Opened {
        model: "scripted".to_owned(),
        kind: None,
    };
    let mut names: Vec<Hash> = [
        shaped(0, 0, opened, &title),
        shaped(1, 1, LineShape::MemorySeen { version: 3 }, &[]),
        said(2, 2, question),
        said(3, 3, answer),
    ]
    .into_iter()
    .map(|line| append(&stores, line))
    .collect();
    let again = LineShape::Again {
        question: names[2],
        how: Rewind::Regenerate,
        by: "owner".to_owned(),
    };
    names.push(append(&stores, shaped(4, 4, again, &[])));
    names
}

/// What `migrate` prints.
fn migrated(instance: &Instance, apply: bool) -> String {
    use suzatary_connect::cast::keys::{AGENT, ROOT};
    let signers = [ROOT, AGENT]
        .map(|seed| prodrome_dag::sign::Secret::new(seed).expect("a seed"))
        .into_iter()
        .collect();
    let mut said = Vec::new();
    migrate(instance, &signers, apply, &mut said).expect("the migration runs");
    String::from_utf8(said).expect("utf-8")
}

#[test]
fn a_retired_line_leaves_and_every_line_that_names_a_renamed_line_follows_it() {
    let instance = fresh_instance("migrate-stores");
    let id = ConversationId::new("2026-12-16-1").expect("a slug");
    let names = written(&instance, &id);
    let stores = instance.conversation_stores();
    let before = read_lines(&instance, &id);
    let keys_before = kept_keys(&instance);

    let said = migrated(&instance, false);
    assert!(
        said.contains("retired MemorySeen line(s) left out: 1")
            && said.contains("written again: 4 (1 with no kind, 1 with no carry)"),
        "{said}"
    );
    assert_eq!(
        kept_keys(&instance),
        keys_before,
        "a dry run writes nothing"
    );

    migrated(&instance, true);
    let after = transcript::read(stores.conversations(), &id).expect("reads");
    assert_eq!(after.lines().len(), 4, "the retired line is gone");
    assert_eq!(
        format!("{:?}", read_lines(&instance, &id).turns),
        format!("{:?}", before.turns),
        "every turn reads as it read"
    );
    assert_eq!(
        format!("{:?}", read_lines(&instance, &id).carried),
        format!("{:?}", before.carried),
        "and carries what it carried"
    );
    let new: Vec<&Hash> = after.lines().iter().map(|written| &written.name).collect();
    let stood: Vec<Carried> = [0, 2, 3, 4]
        .into_iter()
        .map(|at| Carried::From(names[at]))
        .collect();
    let carried: Vec<Carried> = after
        .lines()
        .iter()
        .map(|written| written.line.carried().clone())
        .collect();
    assert_eq!(carried, stood, "each line stands for the line it was");
    let Entry::Again { question, .. } = &after.lines()[3].entry else {
        panic!("the last line asks again");
    };
    assert_eq!(question, new[1], "it names its question by the new name");
    assert_eq!(
        kept_keys(&instance).intersection(&keys_before).count(),
        0,
        "no key of a seal that was replaced is kept"
    );

    let said = migrated(&instance, false);
    assert!(said.contains("written again: 0"), "{said}");
}

/// Each reading `secretary readings` prints, by name: its digest.
fn readings(instance: &Instance) -> std::collections::BTreeMap<String, String> {
    let mut said = Vec::new();
    suzatary_cli::commands::secretary::readings(instance, &mut said).expect("the readings read");
    let said = String::from_utf8(said).expect("utf-8");
    said.lines()
        .next()
        .expect("a line of digests")
        .split(' ')
        .filter_map(|reading| reading.split_once('='))
        .map(|(name, digest)| (name.to_owned(), digest.to_owned()))
        .collect()
}

/// A card of each old form the inbox keeps as a retired act, filed in `id` and dismissed: each
/// leaves a line in the conversation that names it.
fn settled_retired_cards(instance: &Instance, id: &ConversationId) {
    use prodrome_data::literal::codec::Literal as _;
    use suzatary_inbox::secretary::changes::Changeset;
    use suzatary_inbox::secretary::inbox;
    use suzatary_inbox::secretary::inbox_event::{InboxEvent, InboxVocabulary};
    use suzatary_inbox::secretary::proposal::{Proposal, Reasons};
    use suzatary_topics::secretary::filed;

    let words = prodrome_data::event::EventVocabulary::<InboxEvent>::new(&InboxVocabulary);
    let read =
        |stored: &str| prodrome_data::literal::parse_literal(stored, &words).expect("a literal");
    let act = |stored: &str| {
        suzatary_inbox::secretary::changes::Act::from_value(&read(stored)).expect("an act")
    };
    let changes = |stored: &str| {
        Proposal::Changes(Changeset::new("life", vec![act(stored)]).expect("a changeset"))
    };
    let proposals = [
        changes(
            "Add(todo='lease', body='Renew the lease', rationale='it lapses', kind='todo', \
             category='home', priority=FlatPrice(percent=40), detail='', waiting_on='')",
        ),
        changes(
            "Reprice(todo='lease', priority=RecurPrice(days=7, from_percent=80, to_percent=40), \
             rationale='weekly')",
        ),
        Proposal::from_value(&read(
            "GoogleClient(redirect='https://box.example.test/api/oauth/google/callback')",
        ))
        .expect("a proposal"),
    ];
    let stores = instance.conversation_stores();
    let inbox_store = instance.inbox_store();
    let owner = Actor::new("ada").expect("an actor");
    for (minute, proposal) in (10..).zip(proposals) {
        let (_, card) = filed::file(
            stores.conversations(),
            &inbox_store,
            &[],
            at(minute),
            filed::Filing {
                conversation: id,
                proposer: suzatary_inbox::secretary::proposer::Proposer::Secretary,
                proposal,
                reasons: Reasons::new(
                    "the lease letter asks",
                    vec!["todo:life/lease".parse().expect("a reference")],
                )
                .expect("reasons"),
                serves: None,
                revises: None,
            },
        )
        .unwrap_or_else(|refusal| panic!("{}", refusal.message()));
        inbox::dismiss(&inbox_store, &card, &owner, at(minute), "done by hand")
            .unwrap_or_else(|refusal| panic!("{}", refusal.message()));
    }
}

/// The migration over settled cards of every retired form, the lines that name them and a retired
/// line: verify finds nothing after it, and the Inbox waits on what it waited on.
#[test]
fn after_the_migration_verify_finds_nothing_and_the_waiting_list_reads_the_same() {
    let instance = fresh_instance("migrate-stores-settled");
    let id = ConversationId::new("2026-12-16-2").expect("a slug");
    written(&instance, &id);
    settled_retired_cards(&instance, &id);
    let before = readings(&instance);

    let said = migrated(&instance, false);
    for old in [
        "an add or an update with an old price: 0 standing, 1 settled",
        "a reprice whose price is not a flat one: 0 standing, 1 settled",
        "an old Google client act: 0 standing, 1 settled",
    ] {
        assert!(said.contains(old), "{said}");
    }
    migrated(&instance, true);

    let verified = crate::secretary_cli::verify(&instance);
    let printed = String::from_utf8_lossy(&verified.stdout);
    assert!(verified.status.success(), "{printed}");
    let after = readings(&instance);
    assert_eq!(
        after.get("waiting"),
        before.get("waiting"),
        "the Inbox waits on the same"
    );
    assert_eq!(
        after.get("lines"),
        before.get("lines"),
        "every conversation reads the same"
    );
}
