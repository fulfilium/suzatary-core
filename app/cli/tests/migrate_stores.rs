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
