//! A store's objectives are todos of the store. The migration of an `objectives.toml` keeps every
//! price to the last bit, and the fold reads the plan tree from the root's term.

use prodrome_data::change::mk_change;
use prodrome_data::event::{Hash, seal_hash};
use prodrome_data::genesis::mk_genesis;
use prodrome_data::literal::Datetime;
use prodrome_data::policy::Untrusted;
use prodrome_term::fpl;
use prodrome_term::term::{Term, TermF};
use suzatary_base::chains::ChainName;
use suzatary_plan::listed::{Store, Units, Urgency, listed};
use suzatary_plan::migration::migrated;
use suzatary_plan::objectives::{self, ROOT};
use suzatary_plan::wait::Kept;
use suzatary_record::decoration::records_of;
use suzatary_record::record::{Envelope, MarkupSource, TodoEvent, mk_authored, stored};
use suzatary_signatures::believed::Preview;
use suzatary_signatures::chain_set::Read;
use suzatary_todo::shown::open;

fn at(day: u32) -> Datetime {
    Datetime::new(2026, 9, day, 12, 0, 0, 0).expect("a real instant")
}

fn record(id: &str, spec: Term) -> TodoEvent {
    mk_authored(
        id,
        at(1),
        "ada",
        "todo",
        at(1),
        MarkupSource::escaped(&format!("Do {id}")),
        spec,
        vec![],
        "",
        "",
        MarkupSource::empty(),
        None,
        vec![],
        vec![],
        "",
    )
    .expect("a record")
}

fn mean(members: &[&str], p: f64) -> Term {
    let refs = members
        .iter()
        .map(|member| {
            Term::new(TermF::Ref {
                store: None,
                entity: (*member).to_owned(),
            })
        })
        .collect();
    fpl::mk_conj(refs, p).expect("a mean")
}

/// A store of one constant todo for each `(id, fulfillment)`, then `more`.
fn store(todos: &[(&str, f64)], more: Vec<TodoEvent>) -> Vec<(Hash, Envelope)> {
    let begun = Envelope::Genesis(mk_genesis("todos", &format!("{:032x}", 7)).expect("a genesis"));
    let home = seal_hash(&begun);
    let mut objects = vec![(home, begun)];
    for (id, value) in todos {
        let flat = record(id, fpl::mk_flat(*value).expect("a flat"));
        let change = Envelope::Change(mk_change(home, vec![], stored(flat)).expect("a change"));
        objects.push((seal_hash(&change), change));
    }
    let mut preview = Preview::of(objects).expect("a history");
    for event in more {
        preview.ahead(event).expect("written ahead");
    }
    preview.objects().to_vec()
}

fn roadmap() -> ChainName {
    ChainName::new("roadmap").expect("a slug")
}

fn rows(objects: Vec<(Hash, Envelope)>, day: u32) -> Vec<(String, Urgency)> {
    let chain = roadmap();
    let read = Read::of_objects([(chain.clone(), Untrusted::none(), objects)]);
    let stores = [Store {
        chain: &chain,
        kept: Kept::Public,
        units: Units::Unknown,
    }];
    listed(&read.set(at(day)), &stores)
        .rows
        .into_iter()
        .map(|row| (row.row.id, row.reading))
        .collect()
}

fn priced(percent: &str, objective: &str) -> Urgency {
    Urgency::Priced {
        percent: percent.to_owned(),
        objective: objective.to_owned(),
    }
}

const TODOS: [(&str, f64); 6] = [
    ("s1", 0.4),
    ("s2", 0.9),
    ("s3", 0.95),
    ("e1", 0.3),
    ("e2", 0.6),
    ("e3", 0.9),
];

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
/// The file names e3 nowhere, so the migration puts it under the default, ease. The bits are
/// the prices that stage 3's reader of the file gave this store, so the migration keeps every
/// price to the last digit: a stored format's migration.
#[test]
fn a_store_with_objectives_lists_its_todos_by_price() {
    let before = store(&TODOS, Vec::new());
    let genesis = before[0].0;
    let file = format!(
        "genesis = \"{}\"\ndefault = \"ease\"\n\n\
         [[objective]]\nname = \"safety\"\nexponent = -4\ntodos = [\"s1\", \"s2\", \"s3\"]\n\n\
         [[objective]]\nname = \"ease\"\nexponent = -1\ntodos = [\"e1\", \"e2\"]\n",
        genesis.to_hex()
    );
    let chain = roadmap();
    let read = Read::of_objects([(chain.clone(), Untrusted::none(), before.clone())]);
    let set = read.set(at(3));
    let entries = set.entries(&chain).expect("it reads");
    let held = set.held(&chain).expect("it is held");
    let moved = migrated(
        &file,
        &genesis,
        &entries,
        &records_of(&held.sides.0),
        at(2),
        "ada",
    )
    .expect("the file moves");
    assert!(moved.empty.is_empty());
    let after = store(&TODOS, moved.records);

    let read = Read::of_objects([(chain.clone(), Untrusted::none(), after.clone())]);
    let set = read.set(at(3));
    let entries = set.entries(&chain).expect("it reads");
    let held = set.held(&chain).expect("it is held");
    let records = records_of(&held.sides.0);
    let env = set.env(&chain).expect("it reads").expect("an env");
    let prices: Vec<(String, u64, String)> =
        objectives::prices(&open(&entries, &records), &env, set.instant())
            .into_iter()
            .map(|(todo, priced)| {
                (
                    todo.as_str().to_owned(),
                    priced.price.to_bits(),
                    priced.objective.as_str().to_owned(),
                )
            })
            .collect();
    let stage_three = [
        ("e1", 0x3fe7_ffff_ffff_ffff_u64, "ease"),
        ("e2", 0x3fec_f1f1_5ba0_1c3b, "ease"),
        ("e3", 0x3fef_6c62_61db_0fc6, "ease"),
        ("s1", 0x3fe7_12c2_ea2d_f141, "safety"),
        ("s2", 0x3fef_5cc1_2983_6ab0, "safety"),
        ("s3", 0x3fef_b56a_95b2_60d2, "safety"),
    ]
    .map(|(todo, bits, objective)| (todo.to_owned(), bits, objective.to_owned()));
    assert_eq!(prices, stage_three);

    let listed = rows(after, 3);
    let (objectives, tasks): (Vec<_>, Vec<_>) = listed
        .into_iter()
        .partition(|(id, _)| [ROOT, "safety", "ease"].contains(&id.as_str()));
    assert!(
        objectives
            .iter()
            .all(|(_, reading)| *reading == Urgency::Own)
    );
    assert_eq!(
        tasks,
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

/// The fold reads the tree from the store: two objectives under the root, and a todo that no
/// objective names keeps its own reading and prices nothing. Without e3 the ease objective reads
/// `m = ((x^-1 + 1) / 2)^-1` for the other todo at `x`, so e1's price is `√(0.6/1.3)`.
#[test]
fn a_todo_no_objective_names_keeps_its_own_reading() {
    let objects = store(
        &TODOS,
        vec![
            record("safety", mean(&["s1", "s2", "s3"], -4.0)),
            record("ease", mean(&["e1", "e2"], -1.0)),
            record(ROOT, mean(&["safety", "ease"], 0.0)),
        ],
    );
    let listed = rows(objects, 3);
    let reading = |id: &str| {
        listed
            .iter()
            .find(|(row, _)| row == id)
            .map(|(_, reading)| reading.clone())
            .expect("listed")
    };
    assert_eq!(reading("e3"), Urgency::Own);
    assert_eq!(reading("s1"), priced("72.10%", "safety"));
    assert_eq!(reading("e1"), priced("67.94%", "ease"));
}
