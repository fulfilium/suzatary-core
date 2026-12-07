//! The lines' store at the door of the box, and the posts a tab hands to it. A post is built in
//! one line, `door.seal(&entry, Seal::of(conversation).on(&[&head]).under(fixed(9)))`, each
//! variation named; a case is judged in one more, `door.judges(step, &post, Want::Final(why))`.

use std::collections::BTreeMap;

use prodrome_dag::dag::Dag;
use prodrome_data::change::mk_change;
use prodrome_data::event::{Actor, Envelope, Hash, canonical_envelope, seal_hash};
use prodrome_data::genesis::mk_genesis;
use suzatary_api::sync::{Holding, Received};
use suzatary_base::conversation_id::ConversationId;
use suzatary_conversations::secretary::store::{Entry, Kind};
use suzatary_lines::secretary::line_event::{LineEvent, LineVocabulary};
use suzatary_lines::secretary::lines_rule::{LinesRule, SlotKeys, World};
use suzatary_lines::secretary::spoken::Plain;
use suzatary_memory::secretary::locked_text::TextKey;
use suzatary_memory::secretary::words::Words;
use suzatary_store::admission::Beside as _;
use suzatary_testkit::world::Counting;

use crate::kit::{Given, ON_A_DEVICE, TRUSTING, ada, at};
use crate::verdict::{Said, Want, expect};

/// One line posted: its object, its signature by the device's key, and its slots' keys.
pub struct Posted {
    pub change: Envelope<LineEvent>,
    pub keys: Vec<TextKey>,
}

impl Posted {
    pub fn name(&self) -> Hash {
        seal_hash(&self.change)
    }

    pub fn conversation(&self) -> &ConversationId {
        self.change.event().expect("a line").conversation()
    }

    fn prints(&self) -> [String; 2] {
        let key = suzatary_connect::cast::keys::secret(suzatary_connect::cast::keys::PHONE);
        let signed: Envelope<LineEvent> = Envelope::Signed(key.sign(&self.name()));
        [
            canonical_envelope(&self.change),
            canonical_envelope(&signed),
        ]
    }

    fn hex(&self) -> Vec<String> {
        self.keys
            .iter()
            .map(|key| hex::encode(key.bytes()))
            .collect()
    }
}

/// What a sealed line rests on.
enum Rest {
    /// Its conversation's heads as a tab holds them: the opening of `default`, nothing of any
    /// other conversation.
    Heads,
    On(Vec<Hash>),
}

/// How a line is sealed, each variation named: of `default`, resting on that conversation's
/// opening, by the device, as its first line, under keys the door draws.
pub struct Seal<'a> {
    conversation: &'a str,
    rest: Rest,
    by: Actor,
    held: u32,
    under: Option<Given>,
}

impl Default for Seal<'_> {
    fn default() -> Self {
        Seal::of("default")
    }
}

impl<'a> Seal<'a> {
    /// A line of `conversation`, resting on nothing unless it is `default`, which has an opening.
    pub fn of(conversation: &'a str) -> Self {
        Self {
            conversation,
            rest: Rest::Heads,
            by: ada(),
            held: 0,
            under: None,
        }
    }

    pub fn on(mut self, deps: &[&Hash]) -> Self {
        self.rest = Rest::On(deps.iter().map(|dep| (*dep).clone()).collect());
        self
    }

    pub fn by(mut self, actor: &str) -> Self {
        self.by = Actor::new(actor).expect("an actor");
        self
    }

    /// As the writer's `held`th line of the conversation.
    pub fn held(mut self, held: u32) -> Self {
        self.held = held;
        self
    }

    pub fn under(mut self, entropy: Given) -> Self {
        self.under = Some(entropy);
        self
    }
}

/// The lines' store at the door: its genesis, and the conversations it holds.
pub struct Door {
    pub genesis: Hash,
    /// Every object the store holds, by name.
    pub history: Dag<LineEvent>,
    /// Every object of a line the store holds: `default`'s opening, and what it took.
    pub lines: Vec<(Hash, Envelope<LineEvent>)>,
    pub entropy: Counting,
    /// What the box reads beyond the lines: its clock among it.
    pub world: &'static dyn World,
}

/// `line` as the store holds it: a change over `deps`, beside its name.
pub fn stored(genesis: &Hash, line: LineEvent, deps: Vec<Hash>) -> (Hash, Envelope<LineEvent>) {
    let change = Envelope::Change(mk_change(genesis.clone(), deps, line).expect("a change"));
    (seal_hash(&change), change)
}

impl Door {
    /// A store holding `default`'s opening alone.
    pub fn new() -> Self {
        let begun: Envelope<LineEvent> =
            Envelope::Genesis(mk_genesis("lines", &"0".repeat(32)).expect("a genesis"));
        let genesis = seal_hash(&begun);
        let entropy = Counting::default();
        let (default, _) = LineEvent::older(
            ConversationId::new("default").expect("a slug"),
            Actor::new("assistant").expect("an actor"),
            0,
            &Entry::Opened {
                at: at(0),
                title: Words::kept("Secretary".to_owned()),
                model: "a-cli/small".to_owned(),
                kind: Kind::Default,
            },
            &entropy,
        )
        .expect("a line");
        let default = stored(&genesis, default, Vec::new());
        Self {
            history: [(genesis.clone(), begun), default.clone()]
                .into_iter()
                .collect(),
            genesis,
            lines: vec![default],
            entropy,
            world: &ON_A_DEVICE,
        }
    }

    /// The name of `default`'s opening.
    pub fn default_opening(&self) -> Hash {
        self.lines[0].0.clone()
    }

    /// `line` as a tab seals it: a line of `default` rests on its opening, as a tab's line rests
    /// on its conversation's heads.
    pub fn change(&self, line: LineEvent, keys: Vec<TextKey>) -> Posted {
        self.resting(line, keys, Rest::Heads)
    }

    fn resting(&self, line: LineEvent, keys: Vec<TextKey>, rest: Rest) -> Posted {
        let deps = match rest {
            Rest::On(deps) => deps,
            Rest::Heads if line.conversation().as_str() == "default" => {
                vec![self.default_opening()]
            }
            Rest::Heads => Vec::new(),
        };
        let change = mk_change(self.genesis.clone(), deps, line).expect("a change");
        Posted {
            change: Envelope::Change(change),
            keys,
        }
    }

    /// `entry` as a tab seals it.
    pub fn seal(&self, entry: &Entry, seal: Seal) -> Posted {
        let id = ConversationId::new(seal.conversation).expect("a slug");
        let (line, keys) = match &seal.under {
            Some(given) => LineEvent::older(id, seal.by, seal.held, entry, given),
            None => LineEvent::older(id, seal.by, seal.held, entry, &self.entropy),
        }
        .expect("a line");
        self.resting(line, keys, seal.rest)
    }

    /// An opening as a tab seals it: its id its own.
    pub fn opening(&self, entry: &Plain) -> Posted {
        let (line, keys) = LineEvent::begin(ada(), entry, &self.entropy).expect("a line");
        self.change(line, keys)
    }

    /// A line the box wrote to `default`, resting on `deps`: its name.
    pub fn box_wrote(&mut self, entry: &Entry, deps: &[&Hash]) -> Hash {
        let posted = self.seal(entry, Seal::default().by("assistant").on(deps));
        self.keep(&posted)
    }

    /// `line` held as the store holds a line, resting on `deps`: its name.
    pub fn hold(&mut self, line: LineEvent, deps: &[&Hash]) -> Hash {
        let held = stored(
            &self.genesis,
            line,
            deps.iter().map(|dep| (*dep).clone()).collect(),
        );
        let name = held.0.clone();
        self.history.extend([held.clone()]);
        self.lines.push(held);
        name
    }

    /// `posted` handed over, with each slot's key beside its line.
    pub fn post(&self, posted: &[&Posted]) -> Received {
        self.post_in(posted, &[], self.world)
    }

    /// `posted` handed over beside the extra objects `beside`, read by `world`.
    pub fn post_in(
        &self,
        posted: &[&Posted],
        beside: &[String],
        world: &'static dyn World,
    ) -> Received {
        let prints: Vec<String> = posted
            .iter()
            .flat_map(|p| p.prints())
            .chain(beside.iter().cloned())
            .collect();
        let keys: BTreeMap<String, Vec<String>> = posted
            .iter()
            .map(|p| (p.name().as_str().to_owned(), p.hex()))
            .collect();
        let keys = SlotKeys::parse(&keys).expect("the keys parse");
        suzatary_api::sync::receive_changes::<LinesRule>(
            Holding {
                history: &self.history,
                world,
            },
            &prints,
            &keys,
            &ada(),
            &TRUSTING,
        )
    }

    /// The post taken in, as the store's accept does.
    pub fn take(&mut self, received: &Received) {
        for (name, print) in &received.outcome.taken {
            let envelope: Envelope<LineEvent> =
                prodrome_data::event::parse_envelope(&LineVocabulary, print).expect("parses");
            self.history.extend([(name.clone(), envelope.clone())]);
            if matches!(envelope, Envelope::Change(_)) {
                self.lines.push((name.clone(), envelope));
            }
        }
    }

    /// `posted` handed over and taken in: what the door said.
    pub fn adopt(&mut self, posted: &[&Posted]) -> Received {
        let received = self.post(posted);
        self.take(&received);
        received
    }

    /// `posted` kept as the store keeps a line it holds.
    pub fn keep(&mut self, posted: &Posted) -> Hash {
        let held = (posted.name(), posted.change.clone());
        self.history.extend([held.clone()]);
        self.lines.push(held);
        posted.name()
    }

    /// Every line of `posted` handed over in one post.
    pub fn post_all(&self, posted: &[Posted]) -> Received {
        self.post(&posted.iter().collect::<Vec<_>>())
    }

    /// How many of `posted` `received` took.
    pub fn taken_of(received: &Received, posted: &[Posted]) -> usize {
        posted
            .iter()
            .filter(|one| Said::of(received, &one.name()).is_taken())
            .count()
    }

    /// The case `step`: `posted` alone in its post meets `want`.
    pub fn judges(&self, step: &str, posted: &Posted, want: Want) {
        expect(step, &self.post(&[posted]), &posted.name(), want);
    }

    /// The case `step`: `cases` in one post, each meeting its own want. The door's answer.
    pub fn judges_together(&self, step: &str, cases: &[(&Posted, Want)]) -> Received {
        let received = self.post(&cases.iter().map(|(posted, _)| *posted).collect::<Vec<_>>());
        for (posted, want) in cases {
            expect(step, &received, &posted.name(), *want);
        }
        received
    }
}
