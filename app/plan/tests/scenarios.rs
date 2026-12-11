//! How the plan's price behaves on small made-up stores, read through the real path: records in a
//! store, the fold, the root's term, and the kernel's price. The price orders all planning, so
//! each case asserts what the plan says must hold and prints the rest as a table
//! (`cargo test -p suzatary-plan --test all scenarios -- --nocapture`).

use prodrome_data::event::{Hash, TodoId, seal_hash};
use prodrome_data::genesis::mk_genesis;
use prodrome_data::literal::Datetime;
use prodrome_data::policy::Untrusted;
use prodrome_fpl::fpl::{self, Delta};
use prodrome_fpl::plan::{HORIZON, Plan};
use prodrome_term::term::{Term, TermF};
use prodrome_todo::event::mk_completed;
use suzatary_base::chains::ChainName;
use suzatary_plan::listed::{Store, Units, Urgency, listed};
use suzatary_plan::objectives::{self, Planned, Price, key};
use suzatary_plan::wait::Kept;
use suzatary_record::decoration::records_of;
use suzatary_record::group::Group;
use suzatary_record::record::{Envelope, MarkupSource, TodoEvent, mk_authored};
use suzatary_record::todo::plan_value;
use suzatary_signatures::believed::Preview;
use suzatary_signatures::chain_set::Read;
use suzatary_todo::shown::open;

/// The roadmap's five objectives and their weights in the root, strictest first. Each takes the
/// mean of its todos at `PRIORITY_POWER`.
const OBJECTIVES: [(&str, u32); 5] = [
    ("safety", 5),
    ("ease", 4),
    ("speed", 3),
    ("simple", 2),
    ("adopt", 1),
];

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

fn flat(value: f64) -> Term {
    fpl::mk_flat(value).expect("a flat")
}

/// A todo, its function, and the objective that names it (`""` for none).
struct Task {
    id: String,
    term: Term,
    objective: &'static str,
}

fn task(id: &str, term: Term, objective: &'static str) -> Task {
    Task {
        id: id.to_owned(),
        term,
        objective,
    }
}

/// A store of `tasks`, with the five objectives and the root where `rooted`, and `done`
/// completed on day 2. An objective that names no task is not written, since a mean needs a
/// member.
fn store(tasks: &[Task], done: &[&str], rooted: bool) -> Vec<(Hash, Envelope)> {
    let begun = Envelope::Genesis(mk_genesis("todos", &format!("{:032x}", 9)).expect("a genesis"));
    let home = seal_hash(&begun);
    let mut preview = Preview::of(vec![(home, begun)]).expect("a history");
    let mut write = |event: TodoEvent| preview.ahead(event).expect("written ahead");
    for task in tasks {
        write(record(&task.id, task.term.clone()));
    }
    if rooted {
        let mut written = Vec::new();
        for (name, weight) in OBJECTIVES {
            let members: Vec<&str> = tasks
                .iter()
                .filter(|task| task.objective == name)
                .map(|task| task.id.as_str())
                .collect();
            if !members.is_empty() {
                write(record(name, mean(&members, fpl::PRIORITY_POWER)));
                written.push((name, weight));
            }
        }
        write(record("plan", objectives::root(&written)));
    }
    for id in done {
        write(mk_completed(id, at(2), "ada", "").expect("a completion"));
    }
    preview.objects().to_vec()
}

/// One task's row: its objective, its own fulfillment at each day of the horizon, its price and
/// its rank in the store's list.
#[derive(Debug, Clone)]
struct Row {
    id: String,
    objective: String,
    own: Vec<Option<f64>>,
    price: Option<f64>,
    urgency: Urgency,
    rank: usize,
}

/// A store read on `day`: its task rows in list order, and the plan's value with nothing done.
struct Reading {
    rows: Vec<Row>,
    value: Option<f64>,
    planned: Option<Planned>,
    env: fpl::Env,
    now: fpl::Instant,
}

fn read(objects: Vec<(Hash, Envelope)>, day: u32) -> Reading {
    let chain = ChainName::new("plan").expect("a slug");
    let read = Read::of_objects([(chain.clone(), Untrusted::none(), objects)]);
    let set = read.set(at(day));
    let now = set.instant();
    let entries = set.entries(&chain).expect("it reads");
    let held = set.held(&chain).expect("it is held");
    let records = records_of(&held.sides.0);
    let env = set.env(&chain).expect("it reads").expect("an env");
    let open = open(&entries, &records);
    let planned = Planned::of(&open, &env, now);
    let value = planned
        .as_ref()
        .and_then(|planned| planned.valued(&env, now).value(&Plan::new()));
    let prices = objectives::prices(&open, &env, now, &Plan::new());
    let stores = [Store {
        chain: &chain,
        kept: Kept::Public,
        units: Units::Unknown,
    }];
    let listed = listed(&set, &stores).rows;
    let tasks = listed.iter().filter(|row| {
        let record = open
            .iter()
            .find(|(entry, _)| entry.key.as_str() == row.row.id);
        record.is_some_and(|(_, record)| Group::of(&record.payload.spec).is_none())
    });
    let rows = tasks
        .enumerate()
        .map(|(rank, row)| {
            let entry = entries
                .iter()
                .find(|entry| entry.key.as_str() == row.row.id)
                .expect("listed");
            let own = HORIZON
                .iter()
                .map(|days| {
                    let t = fpl::advance(now, Delta::days(i64::from(*days)));
                    match entry.linked().at(t) {
                        fpl::Standing::Term(closed) => fpl::fulfillment(closed, t, &env),
                        fpl::Standing::OnLoop | fpl::Standing::Unknown(_) => None,
                    }
                })
                .collect();
            let found = prices.get(&entry.key);
            Row {
                id: row.row.id.clone(),
                objective: found.map_or(String::new(), |p| {
                    p.groups
                        .iter()
                        .map(TodoId::as_str)
                        .collect::<Vec<_>>()
                        .join(",")
                }),
                own,
                price: found.and_then(|p| match p.price {
                    Price::Open(price) => Some(price),
                    Price::Missed(_) => None,
                }),
                urgency: row.reading.clone(),
                rank: rank + 1,
            }
        })
        .collect();
    Reading {
        rows,
        value,
        planned,
        env,
        now,
    }
}

fn number(value: Option<f64>) -> String {
    value.map_or_else(|| "∅".to_owned(), |v| format!("{v:.4}"))
}

fn print(title: &str, reading: &Reading) {
    println!("\n### {title}\n");
    println!("plan value, nothing done: {}\n", number(reading.value));
    println!("| rank | todo | objective | own on days 0 1 2 4 8 16 32 | price |");
    println!("|---|---|---|---|---|");
    for row in &reading.rows {
        let own: Vec<String> = row.own.iter().map(|v| number(*v)).collect();
        println!(
            "| {} | {} | {} | {} | {} |",
            row.rank,
            row.id,
            row.objective,
            own.join(" "),
            number(row.price)
        );
    }
}

fn row<'a>(reading: &'a Reading, id: &str) -> &'a Row {
    reading
        .rows
        .iter()
        .find(|row| row.id == id)
        .expect("a row of the store")
}

/// The rank of `id` among the rows of its own objective.
fn rank_within(reading: &Reading, id: &str) -> usize {
    let objective = &row(reading, id).objective;
    reading
        .rows
        .iter()
        .filter(|row| &row.objective == objective)
        .position(|row| row.id == id)
        .expect("in its objective")
        + 1
}

fn one_each(value: f64) -> Vec<Task> {
    OBJECTIVES
        .iter()
        .map(|(name, _)| task(&format!("{name}x"), flat(value), name))
        .collect()
}

#[test]
fn scenario_1_equal_own_fulfillment_under_different_objectives() {
    let reading = read(store(&one_each(0.5), &[], true), 3);
    print("1. One todo at 0.5 under each objective", &reading);
    // The plan asks that the safety todo rank first: the root's weights follow the strictness
    // order, so the five todos rank in that order.
    let order: Vec<&str> = reading.rows.iter().map(|row| row.id.as_str()).collect();
    assert_eq!(order, ["safetyx", "easex", "speedx", "simplex", "adoptx"]);
}

#[test]
fn scenario_2_crossover_between_safety_and_ease() {
    println!("\n### 2. A safety todo at 0.8 against an ease todo at x\n");
    println!("| x | safety price | ease price | first |");
    println!("|---|---|---|---|");
    for step in 1..20 {
        let x = f64::from(step) * 0.05;
        let tasks = [
            task("guard", flat(0.8), "safety"),
            task("polish", flat(x), "ease"),
        ];
        let reading = read(store(&tasks, &[], true), 3);
        println!(
            "| {x:.2} | {} | {} | {} |",
            number(row(&reading, "guard").price),
            number(row(&reading, "polish").price),
            reading.rows[0].id
        );
    }
}

#[test]
fn scenario_3_dilution_among_siblings() {
    let mut alone = one_each(0.7);
    alone.push(task("lone", flat(0.2), "ease"));
    let mut crowded = one_each(0.7);
    crowded.push(task("lone", flat(0.2), "ease"));
    crowded.extend((0..30).map(|n| task(&format!("sib{n}"), flat(0.9), "ease")));
    let alone = read(store(&alone, &[], true), 3);
    let crowded = read(store(&crowded, &[], true), 3);
    print(
        "3a. A todo at 0.2 in ease, with the ease todo at 0.7",
        &alone,
    );
    print("3b. The same todo among 30 siblings at 0.9", &crowded);
    assert_eq!(rank_within(&alone, "lone"), 1);
    assert_eq!(rank_within(&crowded, "lone"), 1);
    println!(
        "\nrank in the whole store: {} alone, {} among siblings",
        row(&alone, "lone").rank,
        row(&crowded, "lone").rank
    );
}

#[test]
fn scenario_4_crowded_against_sparse() {
    let mut tasks: Vec<Task> = (0..10)
        .map(|n| task(&format!("busy{n}"), flat(0.5), "ease"))
        .collect();
    tasks.push(task("solo", flat(0.5), "speed"));
    print(
        "4. Ten ease todos at 0.5 against one speed todo at 0.5",
        &read(store(&tasks, &[], true), 3),
    );
}

#[test]
fn scenario_5_lowering_one_todo_never_raises_its_price() {
    let tasks = |x: f64| {
        vec![
            task("moving", flat(x), "ease"),
            task("calm", flat(0.6), "ease"),
            task("still", flat(0.8), "ease"),
            task("other", flat(0.5), "safety"),
        ]
    };
    println!("\n### 5. Lowering one ease todo, the rest fixed\n");
    println!("| own | price | order of the other ease todos |");
    println!("|---|---|---|");
    let mut last: Option<(f64, Vec<String>)> = None;
    for step in (1..20).rev() {
        let x = f64::from(step) * 0.05;
        let reading = read(store(&tasks(x), &[], true), 3);
        let price = row(&reading, "moving").price.expect("priced");
        let others: Vec<String> = reading
            .rows
            .iter()
            .filter(|row| row.objective == "ease" && row.id != "moving")
            .map(|row| row.id.clone())
            .collect();
        println!("| {x:.2} | {price:.4} | {} |", others.join(" "));
        if let Some((before, order)) = &last {
            assert!(price <= *before, "lowering it to {x} raised its price");
            assert_eq!(&others, order, "the others moved at {x}");
        }
        last = Some((price, others));
    }
}

fn mixed() -> Vec<Task> {
    vec![
        task("alpha", flat(0.4), "safety"),
        task("beta", flat(0.7), "safety"),
        task("gamma", flat(0.3), "ease"),
        task("delta", flat(0.6), "ease"),
        task("eps", flat(0.5), "speed"),
        task("zeta", flat(0.8), "simple"),
    ]
}

#[test]
fn scenario_6_doing_the_top_todo() {
    let before = read(store(&mixed(), &[], true), 3);
    print("6a. Before", &before);
    let top = before.rows[0].id.clone();
    let planned = before.planned.as_ref().expect("a plan");
    let valued = planned.valued(&before.env, before.now);
    let counted = valued.value(&Plan::from([(key(&top), 0)]));
    println!("\nplan value with {top} done today: {}", number(counted));
    assert!(counted >= before.value, "doing {top} lowered the plan");
    let after = read(store(&mixed(), &[top.as_str()], true), 3);
    print(&format!("6b. After {top} is done"), &after);
    assert!(
        after.rows.iter().all(|row| row.id != top),
        "{top} is listed"
    );
}

#[test]
fn scenario_7_a_falling_todo_as_its_fall_comes_nearer() {
    let falling = plan_value(
        &fpl::mk_decay(0.9, 0.2, fpl::instant_of(at(11)), Delta::days(8), None)
            .expect("a decay due on day 11"),
    )
    .expect("form C");
    let tasks = [
        task("steady", flat(0.5), "ease"),
        task("cliff", falling, "ease"),
    ];
    let today = read(store(&tasks, &[], true), 3);
    let later = read(store(&tasks, &[], true), 9);
    print(
        "7a. Day 0: steady at 0.5, cliff at 0.9 falling to 0.2 by day 8",
        &today,
    );
    print("7b. Six days later", &later);
    assert!(row(&later, "cliff").rank < row(&today, "cliff").rank);
    // A day after its deadline the todo is missed: no price, and the last row of the list.
    let missed = read(store(&tasks, &[], true), 12);
    print("7c. The day after the deadline", &missed);
    let cliff = row(&missed, "cliff");
    assert!(matches!(cliff.urgency, Urgency::Missed { .. }));
    assert_eq!(cliff.price, None);
    assert_eq!(cliff.rank, missed.rows.len());
}

#[test]
fn scenario_8_one_todo_split_in_two() {
    let others = || {
        vec![
            task("keep", flat(0.6), "safety"),
            task("fast", flat(0.7), "speed"),
            task("near", flat(0.8), "ease"),
        ]
    };
    let mut whole = others();
    whole.push(task("work", flat(0.4), "ease"));
    let mut split = others();
    split.push(task("workone", flat(0.4), "ease"));
    split.push(task("worktwo", flat(0.4), "ease"));
    print(
        "8a. One ease todo at 0.4",
        &read(store(&whole, &[], true), 3),
    );
    print(
        "8b. The same work as two todos at 0.4",
        &read(store(&split, &[], true), 3),
    );
}

#[test]
fn scenario_9_an_objective_whose_todos_are_all_done() {
    let mut tasks = mixed();
    tasks.push(task("gone", flat(0.2), "adopt"));
    let with = read(store(&tasks, &["gone"], true), 3);
    let without = read(store(&mixed(), &[], true), 3);
    print("9. adopt's one todo is done", &with);
    assert_eq!(
        with.value, without.value,
        "the empty objective moved the plan"
    );
    assert!(
        with.rows
            .iter()
            .all(|row| row.price.is_some_and(f64::is_finite))
    );
}

#[test]
fn scenario_10_a_store_with_no_root() {
    let reading = read(store(&mixed(), &[], false), 3);
    print("10. No root", &reading);
    assert!(reading.planned.is_none());
    assert!(reading.rows.iter().all(|row| row.price.is_none()));
    let chain = ChainName::new("plan").expect("a slug");
    let read = Read::of_objects([(
        chain.clone(),
        Untrusted::none(),
        store(&mixed(), &[], false),
    )]);
    let stores = [Store {
        chain: &chain,
        kept: Kept::Public,
        units: Units::Unknown,
    }];
    let rows = listed(&read.set(at(3)), &stores).rows;
    assert!(rows.iter().all(|row| row.reading == Urgency::Own));
}
