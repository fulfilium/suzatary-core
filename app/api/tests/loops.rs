//! The scene of a loop on the box's own answers: two todos whose specs refer to each other are each
//! on a loop, and each page says so in the Prodrome's words; a revise of one that removes its
//! reference heals both from its instant on, and the instant before still reads the loop.

use prodrome_data::event::{Envelope, Hash, mk_sealed, seal_hash};
use prodrome_data::literal::Datetime;
use prodrome_data::policy::Untrusted;
use prodrome_term::fpl::{PRIORITY_POWER, mk_conj, mk_flat, mk_ref};
use prodrome_term::term::Term;
use prodrome_todo::event::{mk_created, mk_spec_revised};
use suzatary_api::routes;
use suzatary_api::wire::TodoPayload;
use suzatary_base::capability::{Rejected, RenderError, Typeset};
use suzatary_base::chains::{ChainName, ChainPolicy, Naming};
use suzatary_base::escape::Escaped;
use suzatary_record::record::{ChainEvent, MarkupSource, TodoEvent, mk_authored};
use suzatary_signatures::chain_set::Read;
use suzatary_todo::render::{Html, Render};
use suzatary_todo::template::Called;
use suzatary_todo::wire::todo::Fulfillment;

struct Unrendered;

impl Typeset for Unrendered {
    fn closed(&self, _source: &str) -> Result<String, Rejected> {
        Err(Rejected::whole("the scene renders nothing"))
    }
}

impl Render for Unrendered {
    fn html(&self, _markup: &Escaped) -> Result<Html, RenderError> {
        Err(RenderError::Refused("the scene renders nothing".into()))
    }

    fn cached(&self, _markup: &Escaped) -> Option<Html> {
        None
    }

    fn warm(&self, _markup: &[Escaped]) -> usize {
        0
    }

    fn page(&self, _page: &Called) -> Result<Html, RenderError> {
        Err(RenderError::Refused("the scene renders nothing".into()))
    }
}

fn at(day: u32) -> Datetime {
    Datetime::new(2026, 10, day, 12, 0, 0, 0).expect("a real instant")
}

fn with(own: f64, other: &str) -> Term {
    mk_conj(
        vec![
            mk_flat(own).expect("a flat"),
            mk_ref(other.to_owned()).expect("a ref"),
        ],
        PRIORITY_POWER,
    )
    .expect("a conj")
}

fn authored(todo: &str, spec: Term) -> TodoEvent {
    mk_authored(
        todo,
        at(2),
        "ada",
        "todo",
        at(2),
        MarkupSource::escaped(&format!("Do {todo}")),
        spec,
        Vec::new(),
        "home",
        "",
        MarkupSource::empty(),
        None,
        vec![],
        vec![],
        "",
    )
    .expect("a record")
}

/// `hen` and `egg` refer to each other from day 2; on day 5 `hen` is revised to a flat price.
fn chain() -> Vec<(Hash, Envelope<ChainEvent>)> {
    let events = vec![
        mk_created("hen", at(1), "ada", "2026-10-01", "").expect("a creation"),
        mk_created("egg", at(1), "ada", "2026-10-01", "").expect("a creation"),
        authored("hen", with(0.5, "egg")),
        authored("egg", with(0.6, "hen")),
        mk_spec_revised("hen", at(5), "ada", mk_flat(0.4).expect("a flat"), "").expect("a revise"),
    ];
    let mut objects: Vec<(Hash, Envelope<ChainEvent>)> = Vec::new();
    for event in events {
        let object = mk_sealed(
            objects.last().map(|(name, _)| name.clone()),
            suzatary_record::record::stored(event),
        );
        objects.push((seal_hash(&object), object));
    }
    objects
}

fn page(read: &Read, policy: &ChainPolicy, day: u32, todo: &str) -> TodoPayload {
    routes::todo(
        &Unrendered,
        policy,
        suzatary_base::zone::Zone::UTC,
        &read.set(at(day)),
        todo,
        None,
    )
    .expect("the todo's page")
}

#[test]
fn two_todos_on_a_loop_show_it_on_both_pages_and_a_revise_heals_both() {
    let name = ChainName::new("life").expect("a slug");
    let policy = ChainPolicy {
        name: name.clone(),
        untrusted: Untrusted::none(),
        roster: std::collections::BTreeSet::new(),
        root: suzatary_connect::cast::keys::root(),
        naming: Naming::AsActs,
    };
    let read = Read::of_objects([(name, Untrusted::none(), chain())]);
    for (todo, text) in [
        (
            "hen",
            "on a loop: hen → egg → hen; to end the loop, revise hen or egg to remove its reference",
        ),
        (
            "egg",
            "on a loop: egg → hen → egg; to end the loop, revise egg or hen to remove its reference",
        ),
    ] {
        let looped = page(&read, &policy, 3, todo);
        let on_loop = looped.entry.on_loop.expect("on a loop on day 3");
        assert_eq!(on_loop.text, text);
        assert_eq!(
            looped.entry.value,
            Some(Fulfillment::of_value(None)),
            "a row on a loop reads absent"
        );
        assert_eq!(
            looped.why,
            suzatary_todo::reading::Why::Unpriced {
                says: format!("It has no number now: it is {text}."),
            }
        );
        let healed = page(&read, &policy, 6, todo);
        assert_eq!(healed.entry.on_loop, None, "{todo} is healed on day 6");
        assert!(
            healed.entry.value.and_then(Fulfillment::number).is_some(),
            "{todo} has a number on day 6"
        );
    }
}
