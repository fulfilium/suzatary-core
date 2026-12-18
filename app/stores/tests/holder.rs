//! The holders an erasure and a reseal empty, as the sweep reads them.

use prodrome_data::literal::Datetime;

use crate::held_lines_fold::seal;
use suzatary_base::conversation_id::ConversationId;
use suzatary_conversations::secretary::model::Turn;
use suzatary_conversations::secretary::store::{Entry, Kind};
use suzatary_lines::secretary::rescrub;
use suzatary_memory::secretary::locked_text::TextKey;
use suzatary_memory::secretary::words::Words;
use suzatary_stores::stores::conversations::InMemory;

fn at(second: u32) -> Datetime {
    Datetime::new(2026, 11, 8, 9, 0, second, 0).expect("an instant")
}

/// Law: a migration forgets every render of the slot it seals again. A model's answer written
/// under older rules holds a code the current rules redact, and its renders hold the code under
/// keys no reading under the current rules derives. `migrate-scrub` seals the slot again, and the
/// sweep that destroys the old key forgets the slot's renders by the slot's name.
#[test]
fn a_migration_forgets_the_renders_of_the_slot_it_seals_again() {
    let held = InMemory::default();
    let id = ConversationId::new("2026-11-12-1").expect("a slug");
    let text = "Your verification code is 482913. fee\n\nThe second block.";
    let entries = [
        Entry::Opened {
            at: at(0),
            title: Words::kept("Codes".to_owned()),
            model: "a-cli/small".to_owned(),
            kind: Kind::Topic,
        },
        Entry::Said {
            at: at(1),
            turn: Turn::Model {
                text: text.to_owned(),
                calls: Vec::new(),
            },
            by: None,
        },
    ];
    let sealed = seal(&held, &id, &entries);
    let answer = sealed[1]
        .first()
        .map(TextKey::name)
        .expect("the answer has a key");
    rescrub::run(held.conversations(), at(9), rescrub::BATCH).expect("migrated");
    assert!(
        held.forgot.sources().contains(&format!("slot {answer}")),
        "{:?}",
        held.forgot.sources()
    );
}
