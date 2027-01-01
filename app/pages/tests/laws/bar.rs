use serde_json::from_value;
use suzatary_conversations::secretary::store::{AnswerState, Kind};
use suzatary_pages::bar::{Bar, Flags, Hold, Msg};
use suzatary_pages::desk::{Desk, Posted};
use suzatary_topics::wire::topics::{ConversationRow, ConversationsPayload, RowWords};
use tiles::Address as _;
use tileshost::{Beside, Desk as _};

use super::desk::desks;
use super::strip::facts;
use crate::cards::*;
use crate::common::*;

fn host(input: suzatary_pages::bar::Input) -> Msg {
    Msg::Host(Box::new(input))
}

fn talks() -> impl Strategy<Value = Vec<ConversationRow>> {
    let words = prop_oneof![
        words().prop_map(|title| RowWords::Read {
            title,
            last: "hi".to_owned(),
            standing: 1,
            unplaced: Vec::new(),
        }),
        Just(RowWords::NotHere { lines: 2 }),
        Just(RowWords::Unread {}),
    ];
    let row = (0..9u8, prop::sample::select(Kind::ALL.to_vec()), words);
    let row = row.prop_map(|(n, kind, words)| ConversationRow {
        id: format!("talk{n}"),
        kind,
        opened: String::new(),
        turns: 2,
        last_at: format!("2026-10-0{}T04:00:00", n + 1),
        answer: AnswerState::Settled,
        words,
    });
    prop::collection::vec(row, 0..4)
}

fn msg() -> impl Strategy<Value = Msg> {
    prop_oneof![
        2 => watched().prop_flat_map(|(w, v)| held(Hold::Rows(w), Just(v))).prop_map(host),
        3 => held(Hold::Desk, desks().prop_map(|desk| printed(&Beside::of(&desk)))).prop_map(host),
        2 => held(Hold::Shell, facts()).prop_map(host),
        2 => held(Hold::Fold, list_fold()).prop_map(host),
        1 => held(Hold::Talks, talks().prop_map(|rows| printed(&ConversationsPayload { conversations: rows }))).prop_map(host),
    ]
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn bar_laws(msgs in prop::collection::vec(msg(), 0..12)) {
        page_laws::<Bar>(|| Flags { context: context(true) }, &msgs);
    }

    /// A page the bar knows by name is called so over its window and in Home, and every other by its own word.
    #[test]
    fn a_page_is_called_as_the_bar_knows_it(mut desk in desks(), name in words()) {
        let drawn = |desk: &Desk| -> Vec<(String, String)> {
            let open = desk.stage().drawing().open.into_iter();
            open.map(|n| (desk.called(&n.page), n.page)).collect()
        };
        let before = drawn(&desk);
        let known = desk.stage().desktop().focused().print();
        let index = json!({ "names": { known.as_str(): name }, "lists": {} });
        let index = from_value(index).expect("an index");
        desk.posted(Posted::Knows { index });
        for (was, now) in before.into_iter().zip(drawn(&desk)) {
            let called = if was.1 == known { name.clone() } else { was.0 };
            prop_assert_eq!(now, (called, was.1));
        }
    }
}
