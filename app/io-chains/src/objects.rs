//! A prodrome's objects on disk, every store's, as an interpreter of [`Prodrome`].
//!
//! Around `EventStore` this keeps a memo keyed by the whole head set (a set of heads names one
//! set of objects in one order), and the store's hold: `EventStore::append` takes an `flock`
//! against other processes, and a `Hold` serialises a read-then-decide-then-append above it.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};
use suzatary_store::store::Graph;

use prodrome_data::event::{Envelope, Hash};
use prodrome_data::husk::{Husking, Sender};
use prodrome_data::policy::Untrusted;
use prodrome_data::schema::Schema;
use prodrome_declared::{Declaration, Declared};
use prodrome_store::store::{EventStore, Replica};
use suzatary_digest::secretary::digest_event::DigestEvent;
use suzatary_record::record::ChainEvent;
use suzatary_store::store::{
    Hold, Prodrome, Reads, Reentrant, Rule, Shut, StoreError, WriteLock, begun,
};
use suzatary_stores::stores::{Kind, Store};

use crate::outside::Outside;
use suzatary_io_access::repository::Checkout;
use suzatary_lines::parts;
use suzatary_os::durable;

/// A prodrome's objects, behind the memo and its hold.
pub struct Objects<E: Schema> {
    events: EventStore<E, Untrusted>,
    remembered: Mutex<Option<Remembered<E>>>,
    reentrant: Reentrant,
    /// What the store refuses to take: an appended event, or a received object.
    door: Door<E>,
    outside: Outside,
}

/// What a store takes.
enum Door<E> {
    /// Every object its schema parses.
    Open,
    /// Every object whose event, where it carries one, the rule takes.
    Events(Rule<E>),
    /// A public store's (`charter.toml` says `public = true`): its genesis and its changes
    /// alone, each change's event taken by the rule. A signature, a key or an epoch speaks for
    /// one deployment's keys, which a published history never holds.
    Public(Rule<E>),
}

/// What one head set's read produced.
struct Remembered<E: Schema> {
    heads: prodrome_dag::dag::Heads,
    graph: std::sync::Arc<Graph<E>>,
    excluded: std::collections::BTreeSet<Hash>,
    /// The fsck's findings, filled on the first ask, since few callers ask.
    verified: Option<Vec<String>>,
}

impl<E: Store> std::fmt::Debug for Objects<E> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Objects")
            .field("kind", &E::KIND)
            .field("root", &self.events.root())
            .finish_non_exhaustive()
    }
}

impl Objects<ChainEvent> {
    /// A chain, or the agent's replica of one, held by this process's threads: a `Genesis`
    /// labelled [`suzatary_record::record::GENESIS`], then one `Change` per event.
    #[must_use]
    pub fn chain(events: suzatary_record::record::EventStore) -> Self {
        Self::new(events)
    }
}

impl<E: Store<Vocabulary: Default>> Objects<E> {
    /// The store at `root`, every writer believed, held by its declared hold: a `Genesis`
    /// labelled with its name, then one `Change` per event.
    #[must_use]
    pub fn open(root: impl Into<std::path::PathBuf>) -> Self {
        Self::new(EventStore::new(root, Untrusted::none()))
    }
}

impl Objects<DigestEvent> {
    /// The digest's history at `root`, held by `digests.lock` across processes. Its summaries'
    /// words live in [`suzatary_io_local::texts::Texts`] beside it, and its writes are made under the memory's
    /// hold. Its door takes a retraction only from one of `owners`, so a forged one is never
    /// stored or pushed.
    #[must_use]
    pub fn digests(
        root: impl Into<std::path::PathBuf>,
        owners: std::collections::BTreeSet<prodrome_data::event::Actor>,
    ) -> Self {
        let mut store = Self::new(EventStore::new(root, Untrusted::none()));
        store.door = Door::Events(Box::new(move |event| {
            suzatary_digest::secretary::digest_policy::Owners(&owners)
                .admits(event)
                .map_err(|refused| Shut::Refused(refused.to_string()))
        }));
        store
    }
}

impl Objects<Declared> {
    /// A plugin's cache-tier store at `root`, opened at its admitted `schema`, held by
    /// `store.lock` across processes.
    #[must_use]
    pub fn plugin(root: impl Into<std::path::PathBuf>, schema: Declaration) -> Self {
        Self::new(EventStore::at(root, Untrusted::none(), schema))
    }
}

impl<E: Schema> Objects<E> {
    /// Opened with the doors its kind says ([`suzatary_stores::stores::Kind::doors`]).
    fn new(events: EventStore<E, Untrusted>) -> Self
    where
        E: Store,
    {
        Self {
            events: events.with_doors(E::KIND.doors()),
            remembered: Mutex::new(None),
            reentrant: Reentrant::default(),
            door: Door::Open,
            outside: Outside::of(E::KIND.doors()),
        }
    }

    /// Under a public charter: its genesis, and the changes whose events `rule` takes.
    #[must_use]
    pub fn public(mut self, rule: Rule<E>) -> Self {
        self.door = Door::Public(rule);
        self
    }

    /// A store opened as alone watching `checkout`'s git stamp beside `objects/`, where the tree
    /// has a `.git` (`crate::outside`).
    #[must_use]
    pub fn in_checkout(mut self, checkout: Checkout) -> Self {
        self.outside = self.outside.in_checkout(checkout);
        self
    }

    /// Watching what `other` watches, as a second holder of the same store.
    #[must_use]
    pub(crate) fn watching_as(mut self, other: &Self) -> Self {
        self.outside = other.outside.again(self.events.doors());
        self
    }

    #[must_use]
    pub fn inner(&self) -> &EventStore<E, Untrusted> {
        &self.events
    }
}

/// The objects a prune husked, and the bytes they no longer take.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LetGo {
    pub objects: usize,
    pub bytes: usize,
}

impl<E: Store + Husking> Objects<E> {
    /// Every whole object `names` names that holds sealed parts replaced by its husk, under the
    /// store's hold ([`EventStore::husk`]).
    ///
    /// # Errors
    /// [`StoreError::Unwritable`]; what was replaced stays.
    pub fn husk(&self, names: &std::collections::BTreeSet<Hash>) -> Result<LetGo, StoreError> {
        let _held = self.locked()?;
        let names: Vec<Hash> = names.iter().cloned().collect();
        let was: BTreeMap<Hash, usize> = names
            .iter()
            .cloned()
            .zip(self.sizes(&names)?)
            .filter_map(|(name, size)| Some((name, size?)))
            .collect();
        let watching = self.watching()?;
        let husked = self.events.husk(names);
        watching.wrote();
        let husked = husked.map_err(|e| Self::not_appended(e))?;
        let now: usize = self.sizes(&husked)?.into_iter().flatten().sum();
        let before: usize = husked.iter().filter_map(|name| was.get(name)).sum();
        Ok(LetGo {
            objects: husked.len(),
            bytes: before.saturating_sub(now),
        })
    }
}

impl<E: Store> Objects<E> {
    /// Its `Genesis` written when it holds nothing, since a replica may not begin one.
    ///
    /// # Errors
    /// The store unreadable, or its `Genesis` not written.
    pub fn begin(&self) -> Result<(), StoreError> {
        let _held = self.locked()?;
        if self.tips()?.is_empty() {
            let watching = self.watching()?;
            let begun = self.events.init(E::LABEL);
            watching.wrote();
            begun.map_err(|e| Self::not_appended(e))?;
        }
        Ok(())
    }

    /// A chain's objects taken in, told to whatever request is being recorded on this thread.
    fn wrote(names: &[Hash]) {
        if E::KIND == Kind::Chain {
            names.iter().for_each(suzatary_store::store::wrote);
        }
    }

    /// The watch opened for a hold: a door it sees is read first, by a record of the heads.
    fn watching(&self) -> Result<crate::outside::Watching<'_>, StoreError> {
        self.outside.before(self.events.root(), || {
            self.events
                .record_heads()
                .map(drop)
                .map_err(|e| Self::not_appended(e))
        })
    }

    fn unreadable(why: impl std::fmt::Display) -> StoreError {
        StoreError::unreadable(E::KIND.name(), why)
    }

    fn not_appended(why: impl std::fmt::Display) -> StoreError {
        StoreError::not_appended(E::KIND.name(), why)
    }

    fn shut(shut: Shut) -> StoreError {
        shut.error(E::KIND.name())
    }

    /// Whether the door takes `event`, offered to be appended as a change.
    fn takes(&self, event: &E) -> Result<(), Shut> {
        match &self.door {
            Door::Open => Ok(()),
            Door::Events(rule) | Door::Public(rule) => rule(event),
        }
    }

    /// Whether the door takes `object`, offered to be received.
    fn receives(&self, object: &Envelope<E>) -> Result<(), Shut> {
        match (&self.door, object) {
            (Door::Open, _) | (Door::Public(_), Envelope::Genesis(_)) => Ok(()),
            (Door::Events(rule), object) => object.event().map_or(Ok(()), rule),
            (Door::Public(rule), Envelope::Change(change)) => rule(&change.event),
            (
                Door::Public(_),
                other @ (Envelope::Sealed { .. }
                | Envelope::Woven { .. }
                | Envelope::Snapshot(_)
                | Envelope::Signed(_)
                | Envelope::KeyAdded(_)
                | Envelope::KeyRevoked(_)),
            ) => Err(Shut::Refused(format!(
                "a public store holds no {}",
                other.name()
            ))),
        }
    }

    /// `look` at what this head set reads: what the same heads produced, or the store read again.
    /// The key is the record of heads (one small file, no listing); what is kept is read from the
    /// files, so a new handle reads what they hold. A door (a pull, a copy, a binary of an older
    /// pin) reads, through a handle that already read, as it was until a hold that lists. A door
    /// that also writes a true record (an older binary) moves the key while the mark keeps the old
    /// history, kept under the new heads until the store's next append or a restart.
    fn with<T>(&self, look: impl FnOnce(&mut Remembered<E>) -> T) -> Result<T, StoreError> {
        let heads =
            parts::part("record", || self.events.heads()).map_err(|e| Self::unreadable(e))?;
        let mut slot = self
            .remembered
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if let Some(held) = slot.as_mut().filter(|held| held.heads == heads) {
            return Ok(look(held));
        }
        let dag = self.events.dag().map_err(|e| Self::unreadable(e))?;
        let excluded = parts::part("excluded", || suzatary_store::store::left_out(&dag));
        Ok(look(slot.insert(Remembered {
            heads,
            graph: std::sync::Arc::new(parts::part("graph", || Graph::over(dag))?),
            excluded,
            verified: None,
        })))
    }

    fn file(&self, name: &str) -> Result<Box<dyn WriteLock + '_>, StoreError> {
        let held =
            durable::hold(&self.events.root().join(name)).map_err(|e| Self::not_appended(e))?;
        Ok(Box::new(held))
    }
}

impl<E: Store> Reads<E> for Objects<E> {
    fn objects(&self) -> Result<Vec<(Hash, Envelope<E>)>, StoreError> {
        self.with(|held| {
            held.graph
                .objects()
                .map(|(name, object)| (name.clone(), object.clone()))
                .collect()
        })
    }

    fn graph(&self) -> Result<std::sync::Arc<Graph<E>>, StoreError> {
        self.with(|held| std::sync::Arc::clone(&held.graph))
    }

    /// The file's own length, read from its metadata alone: what [`Self::literals`] answers of it.
    fn sizes(&self, names: &[Hash]) -> Result<Vec<Option<usize>>, StoreError> {
        names
            .iter()
            .map(|name| {
                let path = self
                    .events
                    .root()
                    .join("objects")
                    .join(format!("{}.py", name.as_str()));
                match std::fs::metadata(&path) {
                    Ok(meta) => usize::try_from(meta.len())
                        .map(Some)
                        .map_err(|e| Self::unreadable(format!("{}: {e}", path.display()))),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
                    Err(e) => Err(Self::unreadable(format!("{}: {e}", path.display()))),
                }
            })
            .collect()
    }

    /// Each the bytes of its own file, checked against its name, read by its name alone: a
    /// missing file is not held, and one that cannot be read or does not hash to its name makes
    /// the store unreadable.
    fn literals(&self, names: &[Hash]) -> Result<Vec<Option<String>>, StoreError> {
        use sha2::Digest as _;
        names
            .iter()
            .map(|name| {
                let path = self
                    .events
                    .root()
                    .join("objects")
                    .join(format!("{}.py", name.as_str()));
                let bytes = match std::fs::read(&path) {
                    Ok(bytes) => bytes,
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
                    Err(e) => return Err(Self::unreadable(format!("{}: {e}", path.display()))),
                };
                if hex::encode(sha2::Sha256::digest(&bytes)) != name.as_str() {
                    return Err(Self::unreadable(format!(
                        "{} does not hash to its name",
                        path.display()
                    )));
                }
                String::from_utf8(bytes)
                    .map(Some)
                    .map_err(|e| Self::unreadable(format!("{}: {e}", path.display())))
            })
            .collect()
    }

    fn excluded(&self) -> Result<std::collections::BTreeSet<Hash>, StoreError> {
        self.with(|held| held.excluded.clone())
    }

    fn tips(&self) -> Result<Vec<Hash>, StoreError> {
        self.events
            .tips()
            .map(|tips| tips.into_iter().collect())
            .map_err(|e| Self::unreadable(e))
    }

    /// Remembered by the head set too: the findings are a function of the objects, which only
    /// grow. A store tampered with under a running process is caught on the next cold read.
    fn verify(&self) -> Vec<String> {
        let findings = || self.findings().iter().map(ToString::to_string).collect();
        self.with(|held| held.verified.get_or_insert_with(findings).clone())
            .unwrap_or_else(|_| findings())
    }
}

impl<E: Store> Objects<E> {
    /// The fsck's findings as values. History beneath the epoch predates signatures: its unsigned
    /// writes are not findings.
    #[must_use]
    pub fn findings(&self) -> Vec<prodrome_dag::dag::Finding> {
        let found = self.events.verify();
        match self.events.dag() {
            Ok(dag) => suzatary_signatures::signatures::since_epoch(&dag, found),
            Err(_) => found,
        }
    }
}

impl<E: Store> Prodrome<E> for Objects<E> {
    fn append(&self, event: E) -> Result<Hash, StoreError> {
        self.takes(&event).map_err(Self::shut)?;
        let mut once = Some(event);
        let names = self.append_each(&mut || Ok(once.take()))?;
        names
            .into_iter()
            .next()
            .ok_or_else(|| Self::not_appended("no event was written"))
    }

    /// One run of the store (`EventStore::append_all`): one hold of its lock and one look for the
    /// whole run, the events decided before a refusal placed.
    fn append_each(
        &self,
        next: &mut dyn FnMut() -> Result<Option<E>, StoreError>,
    ) -> Result<Vec<Hash>, StoreError> {
        let watching = self.watching()?;
        begun(&self.events, E::LABEL).map_err(|e| Self::not_appended(e))?;
        let mut refused = None;
        let events = std::iter::from_fn(|| match next() {
            Ok(Some(event)) => match self.takes(&event) {
                Ok(()) => Some(event),
                Err(shut) => {
                    refused = Some(Self::shut(shut));
                    None
                }
            },
            Ok(None) => None,
            Err(e) => {
                refused = Some(e);
                None
            }
        });
        let written = self.events.append_all(events);
        watching.wrote();
        Self::wrote(match &written {
            Ok(names) => names,
            Err(stopped) => &stopped.placed,
        });
        match (written, refused) {
            (_, Some(refused)) => Err(refused),
            (Ok(names), None) => Ok(names),
            (Err(stopped), None) => Err(Self::not_appended(stopped.why)),
        }
    }

    /// Where the store has a door, every object goes through it first, so a refusal takes
    /// nothing. The objects are a stranger's (SPEC §3): every caller hands over another
    /// party's post, and the box keeps its own files, so a print that does not hash to its name
    /// is refused at every schema, a husking one too.
    fn accept(&self, objects: &[(Hash, String)]) -> Result<Vec<Hash>, StoreError> {
        if !matches!(self.door, Door::Open) {
            for (name, print) in objects {
                let object =
                    prodrome_data::event::parse_envelope::<E>(Replica::schema(&self.events), print)
                        .map_err(|e| Self::not_appended(format!("{}: {e}", name.as_str())))?;
                self.receives(&object)
                    .map_err(|shut| Self::shut(shut.of(name.as_str())))?;
            }
        }
        let by_name: BTreeMap<&Hash, &String> =
            objects.iter().map(|(name, print)| (name, print)).collect();
        let watching = self.watching()?;
        let taken = Replica::receive(
            &self.events,
            by_name.keys().map(|name| (*name).clone()).collect(),
            &|name| by_name.get(name).map(|print| print.as_bytes().to_vec()),
            Sender::Stranger,
        );
        watching.wrote();
        let taken = taken.map_err(|e| Self::not_appended(e))?;
        Self::wrote(&taken);
        Ok(taken)
    }

    fn locked(&self) -> Result<Box<dyn WriteLock + '_>, StoreError> {
        let held: Box<dyn WriteLock + '_> = match E::HOLD {
            Hold::Reentrant => self.reentrant.hold(),
            Hold::File(name) => self.file(name)?,
        };
        // A read under the hold reads a door the watch sees.
        drop(self.watching()?);
        Ok(held)
    }
}

#[cfg(test)]
mod tests {
    use prodrome_data::event::Actor;
    use prodrome_data::literal::Datetime;
    use prodrome_todo::event::{mk_completed, mk_created};
    use suzatary_digest::model_name::ModelName;

    use super::*;
    use suzatary_inbox::secretary::inbox;
    use suzatary_inbox::secretary::inbox::Response;
    use suzatary_inbox::secretary::proposal::{Draft, Proposal, Reasons};
    use suzatary_inbox::secretary::responded::{Done, Performed};

    /// The deployment's writers in these tests: ada, who taps.
    fn owners() -> std::collections::BTreeSet<prodrome_data::event::Actor> {
        [prodrome_data::event::Actor::new("ada").expect("an actor")].into()
    }

    fn store(name: &str) -> (tempfile::TempDir, Objects<ChainEvent>) {
        let dir = suzatary_testkit::scratch("objects");
        let untrusted = Untrusted::of([Actor::new("triage").expect("valid")]);
        let store = Objects::chain(suzatary_record::record::open(
            dir.path().join(name),
            untrusted,
        ));
        (dir, store)
    }

    fn at(day: u32) -> Datetime {
        Datetime::new(2026, 9, day, 12, 0, 0, 0).expect("a real instant")
    }

    /// The digest's door: a retraction written as the triage agent or a plugin is refused
    /// whether appended or received, and nothing is stored; the owner's is taken.
    #[test]
    fn the_digest_takes_a_retraction_only_from_an_owner() {
        use prodrome_data::event::{canonical_envelope, parse_event};
        use suzatary_digest::secretary::digest_event::{DigestEvent, DigestVocabulary};

        let dir = suzatary_testkit::scratch("objects");
        let guarded = Objects::digests(dir.path().join("digests"), owners());
        let node = "a".repeat(64);
        let event = |actor: &str| {
            parse_event::<DigestEvent>(
                &DigestVocabulary::default(),
                &format!(
                    "Retracted(node='{node}', at=datetime(2026, 10, 6, 12, 0, 0), actor='{actor}')"
                ),
            )
            .expect("an event")
        };
        for actor in ["triage", "plugin"] {
            assert!(guarded.append(event(actor)).is_err(), "as {actor}");
        }
        assert!(
            guarded.objects().expect("reads").is_empty(),
            "nothing stored"
        );

        let open = Objects::digests(
            dir.path().join("elsewhere"),
            [Actor::new("triage").expect("an actor")].into(),
        );
        open.append(event("triage"))
            .expect("taken where triage owns");
        let prints: Vec<(Hash, String)> = open
            .objects()
            .expect("reads")
            .into_iter()
            .map(|(name, object)| (name, canonical_envelope(&object)))
            .collect();
        assert!(
            guarded.accept(&prints).is_err(),
            "a forged object is not received"
        );
        assert!(
            guarded.objects().expect("reads").is_empty(),
            "nothing received"
        );

        guarded.append(event("ada")).expect("the owner's is taken");
    }

    /// A damaged print is left out of the read with everything resting on it, and the store
    /// says which: the names a write that deletes must not decide over.
    #[test]
    fn a_damaged_object_is_named_as_left_out_with_what_rests_on_it() {
        let (dir, store) = store("damaged");
        let first = store
            .append(suzatary_record::record::stored(
                mk_created("alpha", at(1), "ada", "", "").expect("valid"),
            ))
            .expect("appends");
        let second = store
            .append(suzatary_record::record::stored(
                mk_completed("alpha", at(2), "ada", "").expect("valid"),
            ))
            .expect("appends");
        assert!(store.excluded().expect("reads").is_empty());
        std::fs::write(
            dir.path()
                .join("damaged/objects")
                .join(format!("{}.py", first.as_str())),
            "Created(not an object",
        )
        .expect("damaged");
        let untrusted = Untrusted::of([Actor::new("triage").expect("valid")]);
        let again = Objects::chain(suzatary_record::record::open(
            dir.path().join("damaged"),
            untrusted,
        ));
        let left_out = again.excluded().expect("reads");
        assert!(
            left_out.contains(&first) && left_out.contains(&second),
            "{left_out:?}"
        );
        assert!(
            again
                .objects()
                .expect("reads")
                .iter()
                .all(|(name, _)| !left_out.contains(name))
        );
    }

    /// A content answer is the file's own bytes, and only of the history: a missing file and
    /// one the history leaves out are not held, and a file that does not hash to its name is
    /// a failure, never an absence.
    #[test]
    fn a_literal_is_its_files_bytes_read_by_its_name() {
        let (dir, store) = store("literals");
        let first = store
            .append(suzatary_record::record::stored(
                mk_created("alpha", at(1), "ada", "", "").expect("valid"),
            ))
            .expect("appends");
        let second = store
            .append(suzatary_record::record::stored(
                mk_completed("alpha", at(2), "ada", "").expect("valid"),
            ))
            .expect("appends");
        let file = |name: &Hash| {
            dir.path()
                .join("literals/objects")
                .join(format!("{}.py", name.as_str()))
        };
        let held = std::fs::read_to_string(file(&second)).expect("the file");
        assert_eq!(
            store
                .literals(std::slice::from_ref(&second))
                .expect("reads"),
            vec![Some(held.clone())]
        );
        assert_eq!(
            store.sizes(std::slice::from_ref(&second)).expect("reads"),
            vec![Some(held.len())],
            "a size is the file's own bytes, what a content answer sends"
        );

        let first_bytes = std::fs::read(file(&first)).expect("the file");
        std::fs::remove_file(file(&first)).expect("removed");
        // A removal by hand is a door the store does not own, read at the next hold that lists.
        store.inner().record_heads().expect("recorded");
        assert_eq!(
            store
                .literals(&[first.clone(), second.clone()])
                .expect("reads"),
            vec![None, Some(held.clone())],
            "a missing file is not held; one resting on it is still its file's bytes, which the \
             history no longer holds"
        );
        assert!(
            store.graph().expect("reads").dag().get(&second).is_none(),
            "the history, which a content question reads once, leaves it out"
        );

        std::fs::write(file(&first), &first_bytes).expect("restored");
        std::fs::write(file(&second), "Created(not this object)").expect("tampered");
        assert!(matches!(
            store.literals(&[second]),
            Err(StoreError::Unreadable { .. })
        ));
    }

    #[test]
    fn the_memo_is_rebuilt_when_a_head_moves() {
        let (_dir, store) = store("memo");
        assert!(store.objects().expect("reads").is_empty());
        let first = store
            .append(suzatary_record::record::stored(
                mk_created("alpha", at(1), "ada", "", "").expect("valid"),
            ))
            .expect("appends");
        let objects = store.objects().expect("reads");
        assert_eq!(
            objects.len(),
            2,
            "the genesis the first write began, and the write"
        );
        // The genesis is no parent, so the linearisation may place it either side of the write.
        assert!(
            objects
                .iter()
                .any(|(_, object)| matches!(object, Envelope::Genesis(_)))
        );
        assert!(objects.iter().any(|(name, _)| *name == first));
        assert_eq!(store.objects().expect("reads"), objects);
        assert_eq!(store.nodes().expect("reads").len(), 2);
        store
            .append(suzatary_record::record::stored(
                mk_completed("alpha", at(2), "ada", "").expect("valid"),
            ))
            .expect("appends");
        assert_eq!(store.objects().expect("reads").len(), 3);
        assert_eq!(store.nodes().expect("reads").len(), 3);
    }

    proptest::proptest! {
        #![proptest_config(proptest::prelude::ProptestConfig::with_cases(16))]

        /// Each read at the same heads is one shared value, and once the heads move the store
        /// lets go of every earlier version.
        #[test]
        fn the_store_keeps_only_its_newest_version(writes in 1usize..6) {
            let (_dir, store) = store("versions");
            let mut earlier = Vec::new();
            for day in 1..=writes {
                let day = u32::try_from(day).expect("a few days");
                store
                    .append(suzatary_record::record::stored(mk_created(&format!("todo-{day}"), at(day), "ada", "", "").expect("valid")))
                    .expect("appends");
                let (graph, nodes) = (store.graph().expect("reads"), store.nodes().expect("reads"));
                proptest::prop_assert!(std::sync::Arc::ptr_eq(&nodes, &store.nodes().expect("reads")));
                proptest::prop_assert!(std::sync::Arc::ptr_eq(&graph, &store.graph().expect("reads")));
                earlier.push((graph, nodes));
            }
            let newest = earlier.pop().expect("one write at least");
            for (graph, _) in &earlier {
                proptest::prop_assert_eq!(std::sync::Arc::strong_count(graph), 1);
            }
            proptest::prop_assert_eq!(std::sync::Arc::strong_count(&newest.0), 2);
        }
    }

    /// A conversation on disk is a `Genesis` and then a `Change` per line, no object holding its
    /// words, a key per slot of them beside it, and the lines read back in the order written.
    #[test]
    fn a_conversation_is_written_as_changes_through_the_door() {
        use suzatary_base::conversation_id::ConversationId;
        use suzatary_conversations::secretary::store::Entry;
        use suzatary_lines::secretary::spoken::Spoken;
        use suzatary_lines::secretary::transcript;

        let dir = suzatary_testkit::scratch("objects");
        let store = lines_at(dir.path().join("conversations"));
        let id = ConversationId::new("2026-09-30-1").expect("an id");
        let at = |second| Datetime::new(2026, 9, 30, 9, 0, second, 0).expect("an instant");
        transcript::start(
            store.conversations(),
            &id,
            &Entry::Opened {
                at: at(0),
                title: suzatary_memory::secretary::words::Words::kept("Morning".to_owned()),
                model: "a fake model".to_owned(),
                kind: suzatary_conversations::secretary::store::Kind::Topic,
            },
        )
        .expect("starts");
        for text in ["sign in at https://example.test/l?token=s3cret", "ok", "ok"] {
            transcript::push(
                store.conversations(),
                &id,
                &Entry::Said {
                    at: at(1),
                    turn: Spoken::person(text.to_owned(), Vec::new(), Vec::new()),
                    by: None,
                },
            )
            .expect("pushes");
        }
        let objects = store.lines.objects().expect("reads");
        let genesis = |o: &Envelope<suzatary_lines::secretary::line_event::LineEvent>| {
            matches!(o, Envelope::Genesis(_))
        };
        assert_eq!(objects.iter().filter(|(_, o)| genesis(o)).count(), 1);
        assert!(
            objects
                .iter()
                .all(|(_, o)| genesis(o) || matches!(o, Envelope::Change(_)))
        );
        assert_eq!(objects.len(), 5);
        assert!(
            store.lines.verify().is_empty(),
            "{:?}",
            store.lines.verify()
        );
        let read = transcript::read(store.conversations(), &id).expect("reads");
        assert_eq!(read.lines().len(), 4);
        for (_, object) in &objects {
            let print = prodrome_data::event::canonical_envelope(object);
            assert!(
                !print.contains("s3cret")
                    && !print.contains("sign in")
                    && !print.contains("Morning")
            );
        }
        assert_eq!(
            files_in(&dir.path().join("lines-keys")),
            4,
            "a key per slot of words"
        );
    }

    /// A fact's words that are there and cannot be read (a directory where the text belongs)
    /// are a failure of the memory's reading, never a fact quietly gone from it.
    #[test]
    fn words_that_cannot_be_read_fail_the_reading() {
        use suzatary_base::conversation_id::ConversationId;
        use suzatary_digest::secretary::memories::Memories;
        use suzatary_memory::secretary::memory::{Fact, Kind, Origin};

        let dir = suzatary_testkit::scratch("objects");
        let history = Objects::open(dir.path().join("memory"));
        let texts = suzatary_io_local::texts::Texts::open(dir.path().join("memory-texts"));
        let cards = Objects::open(dir.path().join("inbox"));
        let (lines, digests) = (
            lines_at(dir.path().join("lines")),
            Objects::digests(dir.path().join("digests"), owners()),
        );
        let digest_texts = suzatary_io_local::texts::Texts::open(dir.path().join("digest-texts"));
        let memories = Memories {
            history: &history,
            texts: &texts,
            cards: &cards,
            entropy: &suzatary_io_local::texts::SystemEntropy,
            digests: suzatary_digest::secretary::digests::Digests {
                history: &digests,
                texts: &digest_texts,
                lines: lines.conversations(),
                owners: &std::collections::BTreeSet::new(),
                compacting: &suzatary_digest::secretary::compacting::Compacting::Off,
            },
        };
        let said = Origin::Turn {
            conversation: ConversationId::new("default").expect("a slug"),
            turn: 0,
        };
        memories
            .remember(
                &Fact::new("He takes the 7:40 train").expect("a fact"),
                Kind::Owner,
                &said,
                Datetime::new(2026, 10, 2, 9, 0, 0, 0).expect("an instant"),
            )
            .expect("remembers");
        assert_eq!(memories.reads().read().expect("reads").facts.len(), 1);
        let text = std::fs::read_dir(dir.path().join("memory-texts"))
            .expect("the texts")
            .next()
            .expect("one text")
            .expect("an entry")
            .path();
        std::fs::remove_file(&text).expect("removed");
        std::fs::create_dir(&text).expect("a directory where the text belongs");
        assert!(memories.reads().read().is_err());
    }

    /// A triage write joining the open card about its todo files the new card and withdraws the
    /// old one under the inbox's one hold, on the box's own file lock, which one process cannot
    /// take twice: it returns.
    #[test]
    fn a_triage_card_joins_under_the_inbox_file_lock() {
        use suzatary_inbox::secretary::changes::{Act, Changeset};
        use suzatary_topics::secretary::filed::{Carding, TriageCards};

        let dir = suzatary_testkit::scratch("objects");
        let root = dir.path().to_path_buf();
        let (sent, joined) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let inbox: Objects<suzatary_inbox::secretary::inbox_event::InboxEvent> =
                Objects::open(root.join("inbox"));
            let lines = lines_at(root.join("lines"));
            let cards = TriageCards::new(lines.conversations(), &inbox);
            let file = |note: &str, at: u32| {
                cards
                    .file(
                        Datetime::new(2026, 10, 24, 9, at, 0, 0).expect("an instant"),
                        Changeset::new(
                            "life",
                            vec![Act::Complete {
                                todo: "permit".to_owned(),
                                note: note.to_owned(),
                            }],
                        )
                        .expect("one act"),
                        Reasons::new(
                            "a message says so",
                            vec!["briefing:2026-10-24".parse().expect("a reference")],
                        )
                        .expect("reasons"),
                        None,
                        &|_| Ok(()),
                    )
                    .expect("filed")
                    .how
            };
            let _ = sent.send((file("filed", 0), file("filed again", 1)));
        });
        let (first, second) = joined
            .recv_timeout(std::time::Duration::from_secs(30))
            .expect("the join returns rather than waiting on its own lock");
        assert_eq!((first, second), (Carding::New, Carding::Joined));
    }

    /// The memory on disk: a `Genesis` and a `Change` per event, no object holding a fact's
    /// words, the words in the text store until forgotten, and beside the objects only the two
    /// locks.
    #[test]
    fn the_memory_keeps_its_words_apart_and_forgetting_deletes_them() {
        use suzatary_base::conversation_id::ConversationId;
        use suzatary_digest::secretary::memories::Memories;
        use suzatary_memory::secretary::memory::{Fact, Kind, Origin};

        let dir = suzatary_testkit::scratch("objects");
        let history = Objects::open(dir.path().join("memory"));
        let texts = suzatary_io_local::texts::Texts::open(dir.path().join("memory-texts"));
        let cards = Objects::open(dir.path().join("inbox"));
        let (lines, digests) = (
            lines_at(dir.path().join("conversations")),
            Objects::digests(dir.path().join("digests"), owners()),
        );
        let digest_texts = suzatary_io_local::texts::Texts::open(dir.path().join("digest-texts"));
        let memories = Memories {
            history: &history,
            texts: &texts,
            cards: &cards,
            entropy: &suzatary_io_local::texts::SystemEntropy,
            digests: suzatary_digest::secretary::digests::Digests {
                history: &digests,
                texts: &digest_texts,
                lines: lines.conversations(),
                owners: &std::collections::BTreeSet::new(),
                compacting: &suzatary_digest::secretary::compacting::Compacting::Off,
            },
        };
        let said = Origin::Turn {
            conversation: ConversationId::new("default").expect("a slug"),
            turn: 0,
        };
        let at = |minute| Datetime::new(2026, 10, 2, 9, minute, 0, 0).expect("an instant");
        let kept = memories
            .remember(
                &Fact::new("He takes the 7:40 train").expect("a fact"),
                Kind::Owner,
                &said,
                at(0),
            )
            .expect("remembers");
        let gone = memories
            .remember(
                &Fact::new("Mira is the accountant").expect("a fact"),
                Kind::Person,
                &said,
                at(1),
            )
            .expect("remembers");
        memories
            .forget(gone.id, at(2), &Actor::new("ada").expect("an actor"))
            .expect("forgets");
        let read = memories.reads().read().expect("reads");
        assert_eq!(read.facts, vec![kept]);
        assert_eq!(read.version, 3);
        assert!(history.verify().is_empty(), "{:?}", history.verify());
        let mut beside: Vec<String> = std::fs::read_dir(dir.path().join("memory"))
            .expect("the store")
            .map(|entry| {
                entry
                    .expect("an entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        beside.sort();
        assert_eq!(
            beside,
            [
                ".gitattributes",
                ".gitignore",
                ".heads",
                ".lock",
                ".writes",
                "memory.lock",
                "objects"
            ]
        );
        let every_byte = |dir: &std::path::Path| -> String {
            std::fs::read_dir(dir)
                .expect("a directory")
                .map(|entry| {
                    std::fs::read_to_string(entry.expect("an entry").path()).expect("text")
                })
                .collect()
        };
        let objects = every_byte(&dir.path().join("memory/objects"));
        assert!(
            !objects.contains("Mira") && !objects.contains("7:40"),
            "{objects}"
        );
        let words = every_byte(&dir.path().join("memory-texts"));
        assert!(words.contains("7:40") && !words.contains("Mira"), "{words}");
        assert_eq!(
            std::fs::read_dir(dir.path().join("memory-texts"))
                .expect("texts")
                .count(),
            1
        );
    }

    /// The conversations' lines at `root`, their keys beside them.
    fn lines_at(root: std::path::PathBuf) -> crate::conversations::ConversationStores {
        let keys = root.with_file_name("lines-keys");
        let runs = root.with_file_name("lines-runs");
        crate::conversations::ConversationStores::open(
            root,
            keys,
            runs,
            std::sync::Arc::new(suzatary_base::capability::Nothing),
            std::sync::Arc::new(suzatary_base::capability::Nothing),
        )
    }

    /// A conversation of 48 lines on disk under `dir`, enough to settle a node of the digest.
    fn spoken(dir: &std::path::Path) -> crate::conversations::ConversationStores {
        use suzatary_base::conversation_id::ConversationId;
        use suzatary_conversations::secretary::store::Entry;
        use suzatary_lines::secretary::spoken::Spoken;
        use suzatary_lines::secretary::transcript;

        let lines = lines_at(dir.join("conversations"));
        let id = ConversationId::new("default").expect("a slug");
        let minute = |m: u32| Datetime::new(2026, 10, 6, 9, m, 0, 0).expect("an instant");
        let opened = Entry::Opened {
            at: minute(0),
            title: suzatary_memory::secretary::words::Words::kept("Morning".to_owned()),
            model: "a fake model".to_owned(),
            kind: suzatary_conversations::secretary::store::Kind::Topic,
        };
        transcript::start(lines.conversations(), &id, &opened).expect("starts");
        for m in 1..48 {
            let said = Entry::Said {
                at: minute(m),
                turn: Spoken::person(format!("line {m}"), Vec::new(), Vec::new()),
                by: Some("ada".into()),
            };
            transcript::push(lines.conversations(), &id, &said).expect("pushes");
        }
        lines
    }

    fn object_file(dir: &std::path::Path, store: &str, name: &Hash) -> std::path::PathBuf {
        dir.join(store)
            .join("objects")
            .join(format!("{}.py", name.as_str()))
    }

    /// The files in `path`, none when it does not exist.
    fn files_in(path: &std::path::Path) -> usize {
        std::fs::read_dir(path).map_or(0, Iterator::count)
    }

    /// Nothing is deleted or summarised over a partial read: with a conversation line damaged, a
    /// forgetting stands and its sweep deletes nothing, a sweep refuses naming the line, and a
    /// summary is refused; read whole again, the sweep deletes what is dead.
    #[test]
    fn nothing_is_deleted_or_summarised_over_a_damaged_line() {
        use suzatary_base::conversation_id::ConversationId;
        use suzatary_digest::secretary::{digest_line::Line, digests::Digests, memories::Memories};
        use suzatary_memory::secretary::memory::{Fact, Kind, Origin};

        let dir = suzatary_testkit::scratch("objects");
        let lines = spoken(dir.path());
        let (history, cards, summaries) = (
            Objects::open(dir.path().join("memory")),
            Objects::open(dir.path().join("inbox")),
            Objects::digests(dir.path().join("digests"), owners()),
        );
        let (texts, digest_texts) = (
            suzatary_io_local::texts::Texts::open(dir.path().join("memory-texts")),
            suzatary_io_local::texts::Texts::open(dir.path().join("digest-texts")),
        );
        let memories = Memories {
            history: &history,
            texts: &texts,
            cards: &cards,
            entropy: &suzatary_io_local::texts::SystemEntropy,
            digests: Digests {
                history: &summaries,
                texts: &digest_texts,
                lines: lines.conversations(),
                owners: &std::collections::BTreeSet::new(),
                compacting: &suzatary_digest::secretary::compacting::Compacting::Off,
            },
        };
        let said = Origin::Turn {
            conversation: ConversationId::new("default").expect("a slug"),
            turn: 0,
        };
        let at = Datetime::new(2026, 10, 6, 10, 0, 0, 0).expect("an instant");
        let fact = Fact::new("Mira is the accountant").expect("a fact");
        let gone = memories
            .remember(&fact, Kind::Person, &said, at)
            .expect("remembers");
        let ada = Actor::new("ada").expect("an actor");
        let node = memories.digests.reads().read().expect("reads").pending()[0].clone();
        let (line, _) = lines
            .lines
            .objects()
            .expect("reads")
            .into_iter()
            .find(|(_, object)| object.event().is_some())
            .expect("a line");
        let print = std::fs::read(object_file(dir.path(), "conversations", &line)).expect("reads");
        std::fs::write(object_file(dir.path(), "conversations", &line), "Said(").expect("damaged");
        let damaged = lines_at(dir.path().join("conversations"));
        let partial = Memories {
            digests: Digests {
                lines: damaged.conversations(),
                ..memories.digests
            },
            ..memories
        };
        partial
            .forget(gone.id, at, &ada)
            .expect("the forgetting stands, whatever its sweep");
        assert_eq!(
            files_in(&dir.path().join("memory-texts")),
            1,
            "its sweep deleted nothing"
        );
        let refused = partial
            .sweep()
            .expect_err("a sweep over a partial read refuses");
        assert!(
            refused.message().contains(line.as_str()),
            "{}",
            refused.message()
        );
        let model = ModelName::parse("claude-sonnet-5-5").expect("a model");
        let summary = Line::new("the first lines").expect("a line");
        let over = vec![node.clone()];
        let refused = partial
            .hold()
            .expect("held")
            .summarize(&node, &summary, over, model, at)
            .expect_err("nothing summarised over a partial read");
        assert!(
            refused.message().contains("left out"),
            "{}",
            refused.message()
        );
        assert_eq!(files_in(&dir.path().join("digest-texts")), 0);
        std::fs::write(object_file(dir.path(), "conversations", &line), print).expect("restored");
        let whole = lines_at(dir.path().join("conversations"));
        let memories = Memories {
            digests: Digests {
                lines: whole.conversations(),
                ..memories.digests
            },
            ..memories
        };
        assert_eq!(memories.sweep().expect("reads whole"), 1);
        assert_eq!(
            files_in(&dir.path().join("memory-texts")),
            0,
            "the dead words go"
        );
    }

    /// A damaged digest event, a retraction here, leaves the sweep deleting nothing.
    #[test]
    fn nothing_is_deleted_over_a_damaged_retraction() {
        use prodrome_data::event::parse_event;
        use suzatary_digest::secretary::digest_event::{DigestEvent, DigestVocabulary};
        use suzatary_digest::secretary::digests::Digests;
        use suzatary_digest::secretary::memories::Memories;

        let dir = suzatary_testkit::scratch("objects");
        let lines = spoken(dir.path());
        let (line, _) = lines
            .lines
            .objects()
            .expect("reads")
            .into_iter()
            .find(|(_, object)| object.event().is_some())
            .expect("a line");
        let summaries = Objects::digests(dir.path().join("digests"), owners());
        let retraction = parse_event::<DigestEvent>(
            &DigestVocabulary::default(),
            &format!(
                "Retracted(node='{}', at=datetime(2026, 10, 6, 10, 0, 0), actor='ada')",
                line.as_str()
            ),
        )
        .expect("a retraction");
        let retracted = summaries.append(retraction).expect("stored");
        std::fs::write(object_file(dir.path(), "digests", &retracted), "Retracted(")
            .expect("damaged");
        let (history, cards, damaged) = (
            Objects::open(dir.path().join("memory")),
            Objects::open(dir.path().join("inbox")),
            Objects::digests(dir.path().join("digests"), owners()),
        );
        let (texts, digest_texts) = (
            suzatary_io_local::texts::Texts::open(dir.path().join("memory-texts")),
            suzatary_io_local::texts::Texts::open(dir.path().join("digest-texts")),
        );
        let memories = Memories {
            history: &history,
            texts: &texts,
            cards: &cards,
            entropy: &suzatary_io_local::texts::SystemEntropy,
            digests: Digests {
                history: &damaged,
                texts: &digest_texts,
                lines: lines.conversations(),
                owners: &std::collections::BTreeSet::new(),
                compacting: &suzatary_digest::secretary::compacting::Compacting::Off,
            },
        };
        let refused = memories
            .sweep()
            .expect_err("a damaged digest event refuses");
        assert!(
            refused.message().contains(retracted.as_str()),
            "{}",
            refused.message()
        );
    }

    fn now() -> Datetime {
        Datetime::new(2026, 9, 28, 9, 0, 0, 0).expect("an instant")
    }

    /// Two threads submitting one proposal on the real store send once: the
    /// hold is the file's, and it waits across threads as across processes.
    #[test]
    fn two_threads_on_the_store_send_once() {
        let dir = suzatary_testkit::this_test().join("inbox");
        let _ = std::fs::remove_dir_all(&dir);
        let caps = Objects::open(&dir);
        let asked = inbox::Asked {
            proposer: suzatary_inbox::secretary::proposer::Proposer::Secretary,
            proposal: Proposal::Email(Draft {
                account: "ada@example.com".to_owned(),
                to: vec!["mira@example.com".to_owned()],
                cc: Vec::new(),
                subject: "Thursday".to_owned(),
                body: "Thursday works.".to_owned(),
                attachments: Vec::new(),
            }),
            reasons: Reasons::new(
                "she asked",
                vec!["mail:abcdef012345".parse().expect("a ref")],
            )
            .expect("reasons"),
            asked: "proposal:default/0".parse().expect("a ref"),
            price: inbox::Price::unpriced(),
        };
        let assistant = Actor::new("assistant").expect("an actor");
        let id = inbox::ask(&caps, asked, &assistant, now()).expect("filed");
        let sends = std::sync::atomic::AtomicUsize::new(0);
        let owner = Actor::new("ada").expect("an actor");
        let responses: Vec<Response> = std::thread::scope(|scope| {
            let taps: Vec<_> = (0..2)
                .map(|_| {
                    scope.spawn(|| {
                        inbox::submit(&caps, &id, &owner, now(), |_| {
                            sends.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                            std::thread::sleep(std::time::Duration::from_millis(50));
                            Ok(Performed::Done(Done::Sent {
                                recipients: vec!["mira@example.com".to_owned()],
                                message_id: "<1@box>".to_owned(),
                            }))
                        })
                        .expect("answered")
                    })
                })
                .collect();
            taps.into_iter()
                .map(|tap| tap.join().expect("a thread"))
                .collect()
        });
        assert_eq!(sends.load(std::sync::atomic::Ordering::SeqCst), 1);
        let said: Vec<String> = responses
            .iter()
            .map(|response| match response {
                Response::Ran(ran) => ran.to_string(),
                Response::Recorded(reading) => reading
                    .shown()
                    .map_or_else(String::new, |answer| answer.response.to_string()),
            })
            .collect();
        assert_eq!(
            said[0], said[1],
            "the second tap answers what the first recorded"
        );
        assert!(
            said[0].starts_with("Sent("),
            "the one send is what both answer: {said:?}"
        );
    }
}
