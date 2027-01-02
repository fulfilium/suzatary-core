//! "Why this number" is an account of the number the page shows: a goal seen at 30% while a todo
//! held it down from 70% reads 70% in both once the todo is done.

use prodrome_data::event::{Envelope, Hash, TodoId, mk_sealed, seal_hash};
use prodrome_data::literal::Datetime;
use prodrome_data::policy::Untrusted;
use prodrome_term::fpl::{mk_decay, mk_flat, mk_mean, mk_ref};
use prodrome_term::term::{Member, Term};
use prodrome_todo::event::{Left, Over, mk_completed, mk_cost_revised, mk_goal_read};
use suzatary_base::chains::{ChainName, ChainPolicy, Naming};
use suzatary_record::record::{ChainEvent, MarkupSource, TodoEvent, mk_authored};
use suzatary_signatures::chain_set::Read;
use suzatary_todo::reading::Why;
use suzatary_todo::wire::todo::Fulfillment;

use crate::kit::page;

fn day(month: u32, day: u32) -> Datetime {
    Datetime::new(2026, month, day, 12, 0, 0, 0).expect("a real instant")
}

fn judged(todo: &str, kind: &str, value: f64) -> TodoEvent {
    authored(todo, kind, mk_flat(value).expect("a flat"))
}

fn authored(todo: &str, kind: &str, spec: Term) -> TodoEvent {
    mk_authored(
        todo,
        day(11, 1),
        "ada",
        kind,
        day(11, 1),
        MarkupSource::escaped(todo),
        spec,
        vec!["Because.".to_owned()],
        "",
        MarkupSource::empty(),
        None,
        vec![],
        vec![],
        "",
    )
    .expect("a record")
}

fn group(members: &[&str]) -> Term {
    let members = members
        .iter()
        .map(|id| Member {
            weight: 1.0,
            term: mk_ref((*id).to_owned()).expect("a reference"),
        })
        .collect();
    mk_mean(members, -4.0).expect("a mean")
}

fn falling() -> Term {
    let end = chrono::NaiveDate::from_ymd_opt(2026, 12, 31)
        .and_then(|day| day.and_hms_opt(12, 0, 0))
        .expect("a real instant");
    mk_decay(0.9, 0.2, end, chrono::Duration::days(60), None).expect("a decay")
}

/// `calm` was seen at 30% while `sweep` left three sevenths of it, and `sweep` is finished. `home`
/// is a group that holds `calm`; `walk` falls toward the end of the year, and `sweep` held it down
/// too.
fn chain() -> Vec<(Hash, Envelope<ChainEvent>)> {
    let id = |name: &str| TodoId::new(name).expect("an id");
    let left = Left::new(3.0 / 7.0).expect("a part");
    let holds = |goal: &str| {
        mk_cost_revised("sweep", day(11, 1), "ada", id(goal), left, "moves").expect("a cost")
    };
    let events = vec![
        judged("calm", "situation", 0.3),
        judged("sweep", "todo", 0.9),
        judged("desk", "todo", 0.9),
        authored("home", "situation", group(&["calm", "desk"])),
        authored("walk", "situation", falling()),
        holds("calm"),
        mk_goal_read(
            "calm",
            day(11, 1),
            "ada",
            mk_flat(0.3).expect("a flat"),
            Over::new([(id("sweep"), left)].into()).expect("one todo"),
            "moves",
        )
        .expect("a reading"),
        holds("walk"),
        mk_completed("sweep", day(11, 20), "ada", "").expect("a completion"),
    ];
    let mut objects: Vec<(Hash, Envelope<ChainEvent>)> = Vec::new();
    for event in events {
        let object = mk_sealed(
            objects.last().map(|(name, _)| *name),
            suzatary_record::record::stored(event),
        );
        objects.push((seal_hash(&object), object));
    }
    objects
}

#[test]
fn the_heading_of_why_is_the_number_of_the_row() {
    let name = ChainName::new("life").expect("a slug");
    let policy = ChainPolicy {
        name: name.clone(),
        untrusted: Untrusted::none(),
        roster: std::collections::BTreeSet::new(),
        root: suzatary_connect::cast::keys::root(),
        naming: Naming::AsActs,
    };
    let read = Read::of_objects([(name, Untrusted::none(), chain())]);
    let under = |on: u32, todo: &str| {
        let shown = page(&read, &policy, day(11, on), todo);
        let number = shown.entry.value.and_then(Fulfillment::number)?;
        let (heading, says) = match shown.why {
            Why::Priced { heading, says, .. } | Why::Leveled { heading, says, .. } => {
                (heading, says)
            }
            Why::Unpriced { says } => panic!("{todo} has a number and no account: {says}"),
        };
        let reads = format!("{:.1}%", number * 100.0);
        assert!(
            heading.ends_with(&reads),
            "{todo}: {heading} is not {reads}"
        );
        Some((reads, says))
    };
    let calm = |on| under(on, "calm").expect("a goal has a level");
    let open = "With all of this done it would be 70.0%. No todo explains the other 30.0%.";
    assert_eq!(calm(10), ("30.0%".to_owned(), open.to_owned()));
    let done = "No open todo holds it down.";
    assert_eq!(calm(22), ("70.0%".to_owned(), done.to_owned()));
    for on in [10, 22] {
        let (_, says) = under(on, "home").expect("a group has a level");
        assert!(
            !says.contains('%'),
            "a group says no number of its own: {says}"
        );
        assert!(under(on, "walk").is_some());
    }
}
