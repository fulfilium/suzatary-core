//! A store's objectives: the tree a declaration builds puts each open todo under exactly one
//! objective, the one that names it or else the declared default.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use prodrome_data::event::{Hash, TodoId, seal_hash};
use prodrome_data::genesis::mk_genesis;
use proptest::prelude::*;
use suzatary_plan::objectives::Objectives;
use suzatary_record::record::Envelope;

const NAMES: [&str; 3] = ["safety", "ease", "speed"];

/// A declaration of the three objectives of [`NAMES`] over the store begun by `genesis`, with
/// `default` the default and each todo of `attached` under the objective of that index.
fn declaration(genesis: &Hash, default: usize, attached: &BTreeMap<usize, usize>) -> String {
    let mut text = format!(
        "genesis = \"{}\"\ndefault = \"{}\"\n",
        genesis.to_hex(),
        NAMES[default]
    );
    for (index, name) in NAMES.iter().enumerate() {
        let todos: Vec<String> = attached
            .iter()
            .filter(|(_, objective)| **objective == index)
            .map(|(todo, _)| format!("\"t{todo}\""))
            .collect();
        let _ = write!(
            text,
            "\n[[objective]]\nname = \"{name}\"\nexponent = -{}\ntodos = [{}]\n",
            index + 1,
            todos.join(", ")
        );
    }
    text
}

fn id(todo: usize) -> TodoId {
    TodoId::new(format!("t{todo}")).expect("an id")
}

proptest! {
    /// Each open todo stands under exactly one objective: the one that names it, else the
    /// default. The objectives keep the declared order, and none stands with no todo.
    #[test]
    fn each_open_todo_is_under_its_objective_or_the_default(
        default in 0..NAMES.len(),
        attached in proptest::collection::btree_map(0usize..10, 0..NAMES.len(), 0..10),
        open in proptest::collection::btree_set(0usize..10, 0..10),
    ) {
        let genesis = seal_hash(&first());
        let objectives = Objectives::parse(&declaration(&genesis, default, &attached))
            .expect("a declaration");
        let ids: Vec<TodoId> = open.iter().copied().map(id).collect();
        let members = objectives.members(&ids);
        let mut seen: Vec<&TodoId> = Vec::new();
        let mut last = None;
        for (objective, todos) in &members {
            let index = NAMES.iter().position(|name| *name == objective.name).expect("declared");
            prop_assert!(last < Some(index), "out of order: {members:?}");
            prop_assert!(!todos.is_empty());
            last = Some(index);
            for todo in todos {
                let todo_index: usize = todo.as_str()[1..].parse().expect("t<n>");
                prop_assert_eq!(index, attached.get(&todo_index).copied().unwrap_or(default));
                seen.push(todo);
            }
        }
        seen.sort();
        prop_assert_eq!(seen, ids.iter().collect::<Vec<_>>());
    }
}

fn first() -> Envelope {
    Envelope::Genesis(mk_genesis("todos", &format!("{:032x}", 7)).expect("a genesis"))
}
