//! "Why this number" is an account of the number the page shows: a goal judged at 30% whose
//! finished linked work gives 70% reads 70% in both.

use prodrome_data::event::{Envelope, Hash, TodoId, mk_sealed, seal_hash};
use prodrome_data::level::{Likelihood, Share};
use prodrome_data::literal::Datetime;
use prodrome_data::moves::{Bound, Move};
use prodrome_data::policy::Untrusted;
use prodrome_term::fpl::{mk_decay, mk_flat, mk_mean, mk_ref};
use prodrome_term::term::{Member, Term};
use prodrome_todo::event::{Effects, mk_completed, mk_effects_revised};
use suzatary_base::chains::{ChainName, ChainPolicy, Naming};
use suzatary_record::record::{ChainEvent, MarkupSource, Record, TodoEvent, mk_authored};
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

/// `calm` is judged at 30%, `sweep` is linked to close four sevenths of the rest, and is finished.
/// `home` is a group that holds `calm`; `walk` falls toward the end of the year and `sweep` moved it
/// too.
fn chain() -> Vec<(Hash, Envelope<ChainEvent>)> {
    let gives_seventy = Move {
        bound: Bound::Closes {
            share: Share::new(4.0 / 7.0).expect("a share"),
        },
        likelihood: Likelihood::CERTAIN,
    };
    let events = vec![
        judged("calm", "situation", 0.3),
        judged("sweep", "todo", 0.9),
        judged("desk", "todo", 0.9),
        authored("home", "situation", group(&["calm", "desk"])),
        authored("walk", "situation", falling()),
        mk_effects_revised::<Record>(
            "sweep",
            day(11, 1),
            "ada",
            Effects::Open {
                moves: ["calm", "walk"]
                    .map(|goal| (TodoId::new(goal).expect("an id"), gives_seventy))
                    .into(),
            },
            "moves",
        )
        .expect("effects"),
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
    let mut leveled = Vec::new();
    let numbers: Vec<(&str, f64)> = ["calm", "sweep", "home", "walk"]
        .into_iter()
        .filter_map(|todo| {
            let shown = page(&read, &policy, day(11, 22), todo);
            let number = shown.entry.value.and_then(Fulfillment::number)?;
            let heading = match shown.why {
                Why::Priced { heading, .. } => heading,
                // Under a heading that reads the level, no other number stands for the todo.
                Why::Leveled { heading, says, .. } => {
                    leveled.push(todo);
                    match todo {
                        "home" => assert!(!says.contains('%'), "{todo}: {says}"),
                        "walk" => assert!(
                            says.contains("Judged on Nov 1.") && !says.contains("as judged"),
                            "{todo}: {says}"
                        ),
                        _ => {}
                    }
                    heading
                }
                Why::Unpriced { says } => panic!("{todo} has a number and no account: {says}"),
            };
            let reads = format!("{:.1}%", number * 100.0);
            assert!(
                heading.ends_with(&reads),
                "{todo}: {heading} is not {reads}"
            );
            Some((todo, number))
        })
        .collect();
    assert!(
        numbers
            .iter()
            .any(|(todo, number)| *todo == "calm" && (number - 0.7).abs() < 1e-9),
        "the goal reads its level: {numbers:?}"
    );
    assert_eq!(leveled, ["calm", "home", "walk"]);
}
