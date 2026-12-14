//! What the box's read routes cost over a store of the live shape: a root, components, a few
//! situations, about 180 open todos that move them, several times as many done and cancelled, and
//! the roadmap and upkeep chains beside it.
//!
//! The measurement, ignored: it prints each route's time on a cold and on a warm set, and does not
//! assert. `cargo test --release -p suzatary-api --test all route_cost -- --ignored --nocapture`

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use prodrome_data::change::mk_change;
use prodrome_data::event::{Hash, TodoId, seal_hash};
use prodrome_data::genesis::mk_genesis;
use prodrome_data::level::{Level, Likelihood};
use prodrome_data::literal::Datetime;
use prodrome_data::moves::{Bound, Move, mk_outcome};
use prodrome_data::policy::Untrusted;
use prodrome_fpl::fpl::{self as linking, Prodrome};
use prodrome_term::fpl;
use prodrome_term::term::{Term, TermF};
use prodrome_todo::event::{Effects, mk_cancelled, mk_completed, mk_effects_revised};
use prodrome_todo::group::{Edge, Group};
use suzatary_api::routes;
use suzatary_base::capability::{Rejected, RenderError, Typeset};
use suzatary_base::chains::ChainName;
use suzatary_base::escape::Escaped;
use suzatary_lines::parts::scoped;
use suzatary_plan::listed::{Store, listed};
use suzatary_plan::priced::Objective;
use suzatary_plan::wait::Kept;
use suzatary_record::record::{Envelope, MarkupSource, Record, TodoEvent, mk_authored, stored};
use suzatary_signatures::believed::Preview;
use suzatary_signatures::chain_set::{ChainSet, Read};
use suzatary_todo::render::{Html, Render};
use suzatary_todo::template::Called;

const SITUATIONS: usize = 40;
const OPEN: usize = 150;
const DONE: usize = 600;
const CANCELLED: usize = 200;
const SMALL: usize = 40;
const PROPOSALS: usize = 760;

struct Unrendered;

impl Typeset for Unrendered {
    fn closed(&self, _source: &str) -> Result<String, Rejected> {
        Err(Rejected::whole("the measurement renders nothing"))
    }
}

impl Render for Unrendered {
    fn html(&self, _markup: &Escaped) -> Result<Html, RenderError> {
        Err(RenderError::Refused(
            "the measurement renders nothing".into(),
        ))
    }

    fn cached(&self, _markup: &Escaped) -> Option<Html> {
        None
    }

    fn warm(&self, _markup: &[Escaped]) -> usize {
        0
    }

    fn page(&self, _page: &Called) -> Result<Html, RenderError> {
        Err(RenderError::Refused(
            "the measurement renders nothing".into(),
        ))
    }
}

fn at(day: u32) -> Datetime {
    Datetime::new(2026, 9, day, 12, 0, 0, 0).expect("a real instant")
}

fn record(kind: &str, id: &str, spec: Term) -> TodoEvent {
    mk_authored(
        id,
        at(1),
        "ada",
        kind,
        at(1),
        MarkupSource::escaped(&format!("Do {id}")),
        spec,
        vec![],
        "",
        MarkupSource::empty(),
        None,
        vec![],
        vec![],
        "",
    )
    .expect("a record")
}

fn id(name: &str) -> TodoId {
    TodoId::new(name).expect("an id")
}

fn level(value: f64) -> Level {
    Level::new(value).expect("a level")
}

fn gain(to: f64) -> Move {
    Move {
        bound: Bound::AtLeast { level: level(to) },
        likelihood: Likelihood::CERTAIN,
    }
}

fn begun(seed: u32) -> (Hash, Vec<(Hash, Envelope)>) {
    let genesis = Envelope::Genesis(mk_genesis("todos", &format!("{seed:032x}")).expect("genesis"));
    let home = seal_hash(&genesis);
    (home, vec![(home, genesis)])
}

fn with(home: Hash, mut objects: Vec<(Hash, Envelope)>, events: Vec<TodoEvent>) -> Preview {
    for event in events {
        let change = Envelope::Change(mk_change(home, vec![], stored(event)).expect("a change"));
        objects.push((seal_hash(&change), change));
    }
    Preview::of(objects).expect("a history")
}

/// A chain of `count` todos with no moves, each one open.
fn plain(seed: u32, count: usize) -> Vec<(Hash, Envelope)> {
    let (home, objects) = begun(seed);
    let todos = (0..count)
        .map(|t| record("todo", &format!("p{t}"), fpl::mk_absent()))
        .collect();
    with(home, objects, todos).objects().to_vec()
}

fn component(name: &str, members: &[String]) -> TodoEvent {
    let edges = members.iter().map(|m| Edge::to(id(m))).collect();
    let group = Group::new(-4.0, edges).expect("a group");
    record("todo", name, group.term().clone())
}

/// The effects of open todo `t`: one to three situations, and a deadline for every fifth.
fn effects_of(t: usize) -> Effects {
    let moves: Vec<(TodoId, Move)> = (0..=t % 3)
        .map(|k| (id(&format!("s{}", (t * 7 + k * 5) % SITUATIONS)), gain(0.9)))
        .collect();
    if t.is_multiple_of(5) {
        let due = mk_outcome(gain(1.0), level(0.1)).expect("an outcome");
        Effects::Due {
            deadline: at(20 + u32::try_from(t % 8).expect("small")),
            moves: moves.into_iter().map(|(s, _)| (s, due)).collect(),
        }
    } else {
        Effects::Open {
            moves: moves.into_iter().collect::<BTreeMap<_, _>>(),
        }
    }
}

/// The price of open todo `t` by its own spec, in the four shapes the live chain holds: a decay
/// toward a deadline (the exact fragment), a `Conj` of two, a `Recur` of its tendings and a
/// `Within`, which the core answers conservatively.
fn priced_as(t: usize) -> Term {
    let lead = 24 + i64::try_from(t % 30).expect("small") * 12;
    let decay = |lead: i64| {
        let due = fpl::instant_of(at(3)) + chrono::Duration::hours(lead);
        fpl::mk_decay(0.05, 0.9, due, chrono::Duration::hours(lead + 24), None).expect("a decay")
    };
    match t % 4 {
        0 => decay(lead),
        1 => fpl::mk_conj(vec![decay(lead), decay(lead / 2)], -4.0).expect("a conj"),
        2 => fpl::mk_recur(
            format!("t{t}"),
            fpl::instant_of(at(1)),
            decay(lead),
            decay(lead),
        )
        .expect("a recur"),
        _ => fpl::mk_within(chrono::Duration::hours(6), -4.0, decay(lead)).expect("a within"),
    }
}

/// The owner's chain: the plan, its situations, the open todos with their moves, and the ended.
fn life() -> Vec<(Hash, Envelope)> {
    let (home, objects) = begun(7);
    let mut events: Vec<TodoEvent> = (0..SITUATIONS)
        .map(|s| {
            record(
                "situation",
                &format!("s{s}"),
                fpl::mk_flat(0.3 + 0.015 * f64::from(u32::try_from(s).expect("small")))
                    .expect("flat"),
            )
        })
        .collect();
    let halves: [Vec<String>; 2] = [0, 1].map(|h| {
        (0..SITUATIONS)
            .filter(|s| s % 2 == h)
            .map(|s| format!("s{s}"))
            .collect()
    });
    for (c, members) in halves.into_iter().enumerate() {
        events.push(component(&format!("c{c}"), &members));
    }
    events.push(component("root", &["c0".to_owned(), "c1".to_owned()]));
    let every = OPEN + DONE + CANCELLED;
    events.extend((0..every).map(|t| {
        let spec = if t < OPEN {
            priced_as(t)
        } else {
            fpl::mk_absent()
        };
        record("todo", &format!("t{t}"), spec)
    }));
    let mut preview = with(home, objects, events);
    for t in 0..OPEN {
        let revised =
            mk_effects_revised::<Record>(&format!("t{t}"), at(2), "ada", effects_of(t), "moves");
        preview.ahead(revised.expect("effects")).expect("ahead");
    }
    for t in OPEN..OPEN + DONE {
        preview
            .ahead(mk_completed(&format!("t{t}"), at(3), "ada", "").expect("done"))
            .expect("ahead");
    }
    for t in OPEN + DONE..every {
        preview
            .ahead(mk_cancelled(&format!("t{t}"), at(3), "ada", "").expect("gone"))
            .expect("ahead");
    }
    preview.objects().to_vec()
}

fn name(text: &str) -> ChainName {
    ChainName::new(text).expect("a slug")
}

fn timed<T>(what: &str, run: impl FnOnce() -> T) -> T {
    let started = Instant::now();
    let (out, parts) = scoped(run);
    eprintln!("  {what:<28} {:?}", started.elapsed());
    if !parts.each().is_empty() {
        eprintln!("    stages {}", parts.line(""));
    }
    out
}

/// What a proposal that serves a todo costs: its term followed through the set.
fn served(set: &ChainSet<'_>) -> Duration {
    let started = Instant::now();
    for n in 0..PROPOSALS {
        let term = Term::new(TermF::Ref {
            store: Some("life".to_owned()),
            entity: format!("t{}", n % OPEN),
        });
        let _ = linking::link_term(&term, &Prodrome::Legacy, set.stores())
            .fulfillment(set.instant(), &prodrome_term::fpl::Env::new());
    }
    started.elapsed()
}

#[test]
#[ignore = "a measurement, printed, not a law"]
fn measure_the_read_routes_over_a_store_of_the_live_shape() {
    let chains = [name("life"), name("roadmap"), name("suzatary")];
    let objects = [life(), plain(8, SMALL), plain(9, SMALL)];
    let read = Read::of_objects(
        chains
            .iter()
            .cloned()
            .zip(objects)
            .map(|(chain, objects)| (chain, Untrusted::none(), objects)),
    );
    let stores: Vec<Store<'_>> = chains
        .iter()
        .map(|chain| Store {
            chain,
            kept: Kept::Public,
        })
        .collect();
    for round in ["cold", "warm"] {
        eprintln!("{round}:");
        let set = timed("the set", || read.set(at(3)));
        for chain in &chains {
            timed(&format!("fold {chain}"), || {
                routes::fold(&Unrendered, chain, &Untrusted::none(), &set, None)
                    .map(|p| p.entries.len())
            })
            .expect("folds");
        }
        timed("prices life", || {
            routes::prices(&chains[0], &set).map(|p| p.prices.len())
        })
        .expect("prices");
        timed("the one list", || {
            listed(&set, &stores, &Objective::Own).rows.len()
        });
        eprintln!("  {PROPOSALS} served proposals   {:?}", served(&set));
    }
}
