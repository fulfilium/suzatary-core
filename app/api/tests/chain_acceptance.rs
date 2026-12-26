//! The chain's door renders a record a device posts before the chain holds it.

use prodrome_dag::sign::Secret;
use prodrome_data::event::{Actor, Hash, canonical_envelope, seal_hash};
use prodrome_data::literal::Datetime;
use prodrome_data::policy::Untrusted;
use prodrome_data::sign::KeyAdded;
use prodrome_store::store::frontier::{Frontiers, KEPT, Since};
use suzatary_api::routes;
use suzatary_base::capability::{Rejected, RenderError, Typeset};
use suzatary_base::escape::Escaped;
use suzatary_record::record::{ChainEvent, Envelope, chain_vocabulary, stored};
use suzatary_store::store::{Prodrome as _, Reads as _};
use suzatary_todo::render::{Cached, Html, Render};
use suzatary_todo::template::Called;

fn chain(root: &Secret) -> suzatary_base::chains::ChainPolicy {
    let actor = |name: &str| Actor::new(name).expect("an actor");
    suzatary_base::chains::ChainPolicy {
        name: suzatary_base::chains::ChainName::new("life").expect("a slug"),
        untrusted: Untrusted::of([actor("triage")]),
        roster: [actor("ada"), actor("triage")].into_iter().collect(),
        root: root.public(),
        naming: suzatary_base::chains::Naming::AsActs,
    }
}

/// Records, at each warm, whether the store already held `record`.
struct Watching<'s> {
    store: &'s suzatary_stores::stores::InMemory<ChainEvent, suzatary_stores::stores::Faulty>,
    record: Hash,
    held: std::sync::Mutex<Vec<bool>>,
}

impl Typeset for Watching<'_> {
    fn closed(&self, source: &str) -> Result<String, Rejected> {
        suzatary_base::capability::parsed(source).map(|()| String::new())
    }
}

impl Render for Watching<'_> {
    fn html(&self, _markup: &Escaped) -> Result<Html, RenderError> {
        Err(RenderError::Unavailable("unrendered".into()))
    }
    fn cached(&self, _markup: &Escaped) -> Cached {
        Cached::Awaited
    }
    fn warm(&self, markup: &[Escaped]) -> usize {
        let held = holds(self.store, &self.record);
        self.held
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push(held);
        markup.len()
    }
    fn page(&self, _page: &Called) -> Result<Html, RenderError> {
        Err(RenderError::Unavailable("unrendered".into()))
    }
}

/// A record a device posts is rendered before the chain holds it: a reader that sees the record
/// finds its rendering, since no page is told to ask again when a rendering lands later.
#[test]
fn a_posted_record_is_rendered_before_the_chain_holds_it() {
    use suzatary_record::record::{MarkupSource, mk_authored};
    let (root, phone) = (
        Secret::new(&"ab".repeat(32)).expect("a seed"),
        Secret::new(&"cd".repeat(32)).expect("a seed"),
    );
    let genesis: Envelope = Envelope::Genesis(
        prodrome_data::genesis::mk_genesis("life", &"ef".repeat(16)).expect("a genesis"),
    );
    let added = Envelope::KeyAdded(KeyAdded {
        genesis: seal_hash(&genesis),
        actor: Actor::new("ada").expect("an actor"),
        key: phone.public(),
    });
    let registered = Envelope::Signed(root.sign(&seal_hash(&added)));
    let store = suzatary_stores::stores::InMemory::<ChainEvent, _>::at(chain_vocabulary());
    store
        .accept(&[&genesis, &added, &registered].map(|o| (seal_hash(o), canonical_envelope(o))))
        .expect("held");
    let record = Envelope::Change(
        prodrome_data::change::mk_change(
            seal_hash(&genesis),
            Vec::new(),
            stored(
                mk_authored(
                    "renewthepassport",
                    suzatary_testkit::world::minutes(0),
                    "ada",
                    "todo",
                    suzatary_testkit::world::minutes(0),
                    MarkupSource::escaped("Renew the passport"),
                    prodrome_term::fpl::mk_absent(),
                    Vec::new(),
                    "",
                    MarkupSource::escaped(""),
                    None,
                    Vec::new(),
                    Vec::new(),
                    "",
                )
                .expect("a record"),
            ),
        )
        .expect("a change"),
    );
    let watching = Watching {
        store: &store,
        record: seal_hash(&record),
        held: std::sync::Mutex::new(Vec::new()),
    };
    let posted = [
        canonical_envelope(&record),
        canonical_envelope(&Envelope::Signed(phone.sign(&seal_hash(&record)))),
    ];
    let (receipt, _) = routes::receive_objects(
        &store,
        &watching,
        &chain(&root),
        &routes::Posted {
            objects: &posted,
            since: &Since::Nothing,
        },
        (
            routes::Books {
                epochs: &suzatary_signatures::epoch::Epochs::remembered(),
                frontiers: &Frontiers::remembered(KEPT),
            },
            Datetime::new(2026, 11, 3, 9, 0, 0, 0).expect("an instant"),
        ),
        &Actor::new("ada").expect("an actor"),
    )
    .expect("answered");
    assert!(
        receipt.adopted.contains(&seal_hash(&record).to_hex()),
        "the record is taken: {:?}",
        receipt.refused
    );
    assert_eq!(
        *watching
            .held
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner),
        vec![false],
        "warmed once, before the chain held the record"
    );
    assert!(holds(&store, &seal_hash(&record)), "and then held");
}

/// Whether `store` holds the object `name`.
fn holds(
    store: &suzatary_stores::stores::InMemory<ChainEvent, suzatary_stores::stores::Faulty>,
    name: &Hash,
) -> bool {
    store
        .objects()
        .expect("objects")
        .iter()
        .any(|(held, _)| held == name)
}
