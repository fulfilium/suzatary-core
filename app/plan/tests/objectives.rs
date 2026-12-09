//! A store's objectives: the tree a declaration builds puts each open todo under exactly one
//! objective, the one that names it or else the declared default; and the one list orders a
//! store that declares objectives by the kernel's price.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use prodrome_data::change::mk_change;
use prodrome_data::event::{Hash, TodoId, seal_hash};
use prodrome_data::genesis::mk_genesis;
use prodrome_data::literal::Datetime;
use prodrome_data::policy::Untrusted;
use prodrome_term::fpl;
use proptest::prelude::*;
use suzatary_base::chains::ChainName;
use suzatary_plan::listed::{Ranking, Store, Units, Urgency, listed};
use suzatary_plan::objectives::Objectives;
use suzatary_plan::wait::Kept;
use suzatary_record::record::{Envelope, MarkupSource, mk_authored, stored};
use suzatary_signatures::chain_set::Read;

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

fn at(day: u32) -> Datetime {
    Datetime::new(2026, 9, day, 12, 0, 0, 0).expect("a real instant")
}

fn first() -> Envelope {
    Envelope::Genesis(mk_genesis("todos", &format!("{:032x}", 7)).expect("a genesis"))
}

/// A store of one todo for each `(id, fulfillment)`, each a constant.
fn store(todos: &[(&str, f64)]) -> Vec<(Hash, Envelope)> {
    let begun = first();
    let home = seal_hash(&begun);
    let mut objects = vec![(home, begun)];
    for (id, value) in todos {
        let record = mk_authored(
            id,
            at(1),
            "ada",
            "todo",
            at(1),
            MarkupSource::escaped(&format!("Do {id}")),
            fpl::mk_flat(*value).expect("a flat"),
            vec![],
            "",
            "",
            MarkupSource::empty(),
            None,
            vec![],
            vec![],
            "",
        )
        .expect("a record");
        let change = Envelope::Change(mk_change(home, vec![], stored(record)).expect("a change"));
        objects.push((seal_hash(&change), change));
    }
    objects
}

/// Six constant todos in two objectives. Each course reads the same at every instant of the
/// plan's horizon, so the mean over the days is that reading, and with every todo done the
/// tree reads 1. The price of `x` is the tree with every other todo done, so its objective
/// reads `m = ((x^p + 2) / 3)^(1/p)`, the other reads 1, and the geometric root reads `√m`:
///
/// | todo | objective, p | own  | m       | price  |
/// |------|--------------|------|---------|--------|
/// | s1   | safety, −4   | 0.40 | 0.51990 | 0.7210 |
/// | e1   | ease, −1     | 0.30 | 0.56250 | 0.7500 |
/// | e2   | ease, −1     | 0.60 | 0.81818 | 0.9045 |
/// | s2   | safety, −4   | 0.90 | 0.96054 | 0.9801 |
/// | e3   | ease, −1     | 0.90 | 0.96429 | 0.9820 |
/// | s3   | safety, −4   | 0.95 | 0.98187 | 0.9909 |
///
/// The strict objective puts s1 before e1, which its own reading would put after it, and s2
/// before e3 at an equal own reading. No objective names e3, so it is under the default, ease.
#[test]
fn a_store_with_objectives_lists_its_todos_by_price() {
    let todos = [
        ("s1", 0.4),
        ("s2", 0.9),
        ("s3", 0.95),
        ("e1", 0.3),
        ("e2", 0.6),
        ("e3", 0.9),
    ];
    let objects = store(&todos);
    let genesis = objects[0].0;
    let objectives = Objectives::parse(&format!(
        "genesis = \"{}\"\ndefault = \"ease\"\n\n\
         [[objective]]\nname = \"safety\"\nexponent = -4\ntodos = [\"s1\", \"s2\", \"s3\"]\n\n\
         [[objective]]\nname = \"ease\"\nexponent = -1\ntodos = [\"e1\", \"e2\"]\n",
        genesis.to_hex()
    ))
    .expect("a declaration");
    let chain = ChainName::new("roadmap").expect("a slug");
    let read = Read::of_objects([(chain.clone(), Untrusted::none(), objects)]);
    let stores = [Store {
        chain: &chain,
        kept: Kept::Public,
        units: Units::Unknown,
        ranking: Ranking::Objectives(&objectives),
    }];
    let rows: Vec<(String, Urgency)> = listed(&read.set(at(3)), &stores)
        .rows
        .into_iter()
        .map(|row| (row.row.id, row.reading))
        .collect();
    let priced = |percent: &str, objective: &str| Urgency::Priced {
        percent: percent.to_owned(),
        objective: objective.to_owned(),
    };
    assert_eq!(
        rows,
        [
            ("s1".to_owned(), priced("72.10%", "safety")),
            ("e1".to_owned(), priced("75.00%", "ease")),
            ("e2".to_owned(), priced("90.45%", "ease")),
            ("s2".to_owned(), priced("98.01%", "safety")),
            ("e3".to_owned(), priced("98.20%", "ease")),
            ("s3".to_owned(), priced("99.09%", "safety")),
        ]
    );
}
