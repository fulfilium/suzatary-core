//! The Inbox's shared part on a page: where each card's tap stands, how a tap is made, and the program that lets a page
//! hold the part.
use std::collections::BTreeMap;
use std::fmt;

use prodrome_data::sign::{PublicKey, Signature};
use prodrome_json::FromJson;
use prosopon_store::server::SERVER;
use serde::Serialize;
use suzatary_inbox::secretary::inbox::ProposalId;
use suzatary_inbox::secretary::sealed_value::SealedValue;
use suzatary_inbox::secretary::tap_answer::TapAnswer;
use suzatary_taps::opening::{Begun, Held, Opens, Read};
use suzatary_taps::{Asks, Stand, Tap, Taps};
use suzatary_topics::wire::topics::ProposalRow;
use viewtree::gap::pinned;
use viewtree::host::Hosted;
use viewtree::live::{self, Live, Spoken};
use viewtree::page::{Input, Offer, Pressed, Reply, Slot};
use viewtree::replica::{Computes, End, Heads, Network};
use viewtree::state::{KnownPart, ObjectKey, Said, Update};
use viewtree::{Handle, Node, Parts, Program, Sealed, Source, Subs, view};

#[derive(Parts)]
#[store(Held)]
#[expect(dead_code, reason = "a struct of parts is never a value")]
pub(crate) struct State {
    #[place(shared = "taps")]
    taps: Taps,
}

/// A tap on its way into the store, and what the card was drawn from when it was tapped.
#[derive(Debug, Clone)]
pub(crate) struct Draft {
    pub(crate) proposal: ProposalId,
    pub(crate) over: Vec<String>,
    pub(crate) goes: Goes,
}

/// When a tap goes out to the box.
#[derive(Debug, Clone)]
pub(crate) enum Goes {
    AtOnce,
    /// After `ms`, while a notice says `words` beside an Undo.
    Held {
        words: String,
        ms: u32,
    },
}

/// How far a tap that is not in the store yet has got.
#[derive(Debug, Clone)]
enum Making {
    /// The host seals its value, or signs the device it trusts; the note goes into the tap.
    Sealing(Draft, String),
    /// Whole but for its instant.
    Whole(Draft, TapAnswer),
    /// Until the store holds what the card was drawn from.
    Waiting(Draft, TapAnswer, u64),
    /// It could not be made, in these words.
    Failed(String),
}

/// What the host gives for a tap that needs it.
#[derive(Debug, Clone, FromJson)]
#[serde(tag = "type")]
pub(crate) enum Given {
    /// The typed value, sealed for the box alone.
    Value { sealed: String },
    /// This device's signature over the registration of the device that the card asks to trust.
    Endorsed { key: String, signature: String },
}

impl Given {
    fn tap(self, note: String) -> Result<TapAnswer, String> {
        match self {
            Self::Value { sealed } => SealedValue::try_from(sealed)
                .map(|sealed| TapAnswer::Value { note, sealed })
                .map_err(|e| e.to_string()),
            Self::Endorsed { key, signature } => Ok(TapAnswer::Endorse {
                note,
                key: PublicKey::new(&key).map_err(|e| e.to_string())?,
                signature: Signature::new(&signature).map_err(|e| e.to_string())?,
            }),
        }
    }
}

/// The tap could not be made; the card says why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Unmade;

/// Where a card stands with the person's answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stance<'a> {
    Undecided,
    /// The page does not know yet whether the card was answered, or the answer waits for its sealed
    /// value or for the card's own objects.
    Waits,
    /// The answer could not be made, in these words: the card asks again.
    Unkept(&'a str),
    /// The box said no, in its words: the card asks again.
    Refused(&'a str),
    /// The answer, given at `since`, has not left the device, and Undo takes it back.
    Held {
        since: u64,
    },
    Going,
}

impl Stance<'_> {
    /// Whether the card is answered, so it asks nothing more of the person.
    #[must_use]
    pub(crate) const fn took(&self) -> bool {
        match self {
            Self::Held { .. } | Self::Going => true,
            Self::Undecided | Self::Waits | Self::Unkept(_) | Self::Refused(_) => false,
        }
    }
}

#[derive(Clone, Default)]
enum Inbox {
    /// The device's copy is not read yet.
    #[default]
    Away,
    /// It could not be read, in these words.
    Unread(String),
    Open(Box<Opens>, Box<Live<State>>),
}

/// The Inbox's shared part, with the taps that are not in it yet.
#[derive(Clone, Default)]
pub struct Shared {
    inbox: Inbox,
    /// The device's copy while it is read. What `inbox` is stands until that is done.
    coming: Option<Begun>,
    making: BTreeMap<ProposalId, Making>,
}

impl fmt::Debug for Shared {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let known = self
            .live()
            .map(|live| live.known().map(|known| &known.taps));
        f.debug_struct("Shared")
            .field("taps", &known)
            .field("making", &self.making)
            .finish_non_exhaustive()
    }
}

impl Shared {
    fn live(&self) -> Option<&Live<State>> {
        match &self.inbox {
            Inbox::Away | Inbox::Unread(_) => None,
            Inbox::Open(_, live) => Some(live),
        }
    }

    /// Takes what the host opens the Inbox with. The host gives it again each time that the box moves, with what the device
    /// kept when the tab opened. A talk that this would begin again stays as it is: it holds that and what came since, the
    /// person's taps among it.
    pub(crate) fn opened(&mut self, begun: Begun) {
        if self.talks(begun.opens()) {
            self.coming = None;
        } else if self.coming.as_ref().map(Begun::opens) != Some(begun.opens()) {
            self.reads(begun);
        }
    }

    /// Whether the page is in the talk that `opens` begins. One that failed is over.
    fn talks(&self, opens: &Opens) -> bool {
        matches!(&self.inbox, Inbox::Open(of, live) if **of == *opens && live.known().is_ok())
    }

    fn reads(&mut self, begun: Begun) {
        self.coming = None;
        match begun.more() {
            Ok(Read::Part(begun)) => self.coming = Some(begun),
            Ok(Read::Whole(opens, store)) => self.whole(opens, store),
            Err(words) => self.unread(words),
        }
    }

    /// Whether the device's copy is read in part, so the page asks for another step.
    #[must_use]
    pub(crate) const fn comes(&self) -> bool {
        self.coming.is_some()
    }

    /// Reads more of the device's copy.
    pub(crate) fn more(&mut self) {
        if let Some(begun) = self.coming.take() {
            self.reads(begun);
        }
    }

    fn whole(&mut self, opens: Opens, store: Held) {
        let live = Live::start(StateReplica {
            store,
            taps: Computes::tab(),
        });
        let live = match self.live() {
            None => live,
            Some(before) => live.on_the_device_of(before),
        };
        self.inbox = Inbox::Open(Box::new(opens), Box::new(live));
        self.offer();
    }

    pub(crate) fn unread(&mut self, words: String) {
        match self.inbox {
            Inbox::Away | Inbox::Unread(_) => self.inbox = Inbox::Unread(words),
            Inbox::Open(..) => {}
        }
    }

    /// Whether an answer is still to come that says which cards are tapped.
    #[must_use]
    pub(crate) fn away(&self) -> bool {
        match &self.inbox {
            Inbox::Away => true,
            Inbox::Unread(_) => false,
            Inbox::Open(_, live) => live.known().is_ok_and(|known| known.taps.at.is_none()),
        }
    }

    /// The taps, once the page knows them: before that a card must not ask.
    fn taps(&self) -> Option<&KnownPart<Taps>> {
        let taps = &self.live()?.known().ok()?.taps;
        taps.at.is_some().then_some(taps)
    }

    fn stand(&self, proposal: &ProposalId) -> Option<&Stand> {
        self.taps()?.value.get(proposal.as_str())
    }

    #[must_use]
    pub(crate) fn stance(&self, row: &ProposalRow) -> Stance<'_> {
        match self.making.get(&row.proposal) {
            Some(Making::Whole(..)) => return Stance::Going,
            // The host reads a typed value from the card's own field, so the card stands until it has.
            Some(Making::Sealing(..) | Making::Waiting(..)) => return Stance::Waits,
            Some(Making::Failed(words)) => return Stance::Unkept(words),
            None => {}
        }
        let Some(taps) = self.taps() else {
            return Stance::Waits;
        };
        let Some(stand) = taps.value.get(row.proposal.as_str()) else {
            return Stance::Waits;
        };
        let latest = taps.own.get(&row.proposal).and_then(|own| own.last());
        let latest = latest.map(|(_, written)| written);
        match (stand.asks, latest) {
            (Asks::Tapped | Asks::Closed, Some(tap)) if tap.standing.waits() => {
                Stance::Held { since: tap.at }
            }
            (Asks::Tapped | Asks::Closed, _) => Stance::Going,
            (Asks::Open, None) => Stance::Undecided,
            (Asks::Open, Some(tap)) => match tap.standing.refused() {
                Some(words) => Stance::Refused(words),
                // The box answered the tap and asks again: the card on the screen is still the one from before.
                None if !stand.drew(&row.over) => Stance::Going,
                None => Stance::Undecided,
            },
        }
    }

    /// Begins a tap whose words are whole: it waits for its instant.
    pub(crate) fn tapped(&mut self, draft: Draft, answer: TapAnswer) {
        self.put(draft.proposal.clone(), Making::Whole(draft, answer));
    }

    /// Begins a tap that the host seals.
    pub(crate) fn seals(&mut self, draft: Draft, note: String) {
        self.put(draft.proposal.clone(), Making::Sealing(draft, note));
    }

    pub(crate) fn failed(&mut self, proposal: &ProposalId, words: String) {
        self.put(proposal.clone(), Making::Failed(words));
    }

    fn put(&mut self, proposal: ProposalId, making: Making) {
        self.making.insert(proposal, making);
    }

    /// The host's answer for a tap that it sealed. The tap is whole then, unless the answer says why it is not.
    pub(crate) fn sealed(
        &mut self,
        proposal: &ProposalId,
        answer: Result<Given, String>,
    ) -> Result<(), Unmade> {
        let Some(Making::Sealing(draft, note)) = self.making.remove(proposal) else {
            return Ok(());
        };
        match answer.and_then(|sealed| sealed.tap(note)) {
            Ok(tap) => {
                self.tapped(draft, tap);
                Ok(())
            }
            Err(words) => {
                self.failed(proposal, words);
                Err(Unmade)
            }
        }
    }

    /// The instant of a tap, which makes it a write.
    pub(crate) fn at(&mut self, proposal: &ProposalId, at: u64) {
        match self.making.remove(proposal) {
            Some(Making::Whole(draft, answer)) => {
                self.put(proposal.clone(), Making::Waiting(draft, answer, at));
                self.offer();
            }
            Some(other @ (Making::Sealing(..) | Making::Waiting(..) | Making::Failed(_))) => {
                self.put(proposal.clone(), other);
            }
            None => {}
        }
    }

    /// Writes each tap that waits and whose card the store now holds as it was drawn.
    fn offer(&mut self) {
        for (proposal, making) in std::mem::take(&mut self.making) {
            let ready = |draft: &Draft| {
                self.stand(&proposal)
                    .is_some_and(|stand| stand.holds(&draft.over))
            };
            match making {
                Making::Waiting(draft, answer, at) if ready(&draft) => {
                    self.write(draft, answer, at);
                }
                making @ (Making::Sealing(..)
                | Making::Whole(..)
                | Making::Waiting(..)
                | Making::Failed(_)) => self.put(proposal, making),
            }
        }
    }

    fn write(&mut self, draft: Draft, answer: TapAnswer, at: u64) {
        let Draft {
            proposal,
            over,
            goes,
        } = draft;
        let tap = Tap { proposal, answer };
        let update = match goes {
            Goes::AtOnce => State::taps(tap),
            Goes::Held { words, ms } => Update::held(words, ms, [tap]),
        };
        let over = Heads::from([(SERVER.to_owned(), over)]);
        self.step(live::Msg::Write(update.made_over(&over), at));
    }

    /// Takes the person's last tap on the card back, while it is held.
    pub(crate) fn take_back(&mut self, proposal: &ProposalId) {
        let own = self.taps().and_then(|taps| taps.own.get(proposal));
        let wait = own.and_then(|own| own.last()?.1.wait.clone());
        if let Some(wait) = wait {
            self.step(live::Msg::End(wait, End::Back));
        }
    }

    fn step(&mut self, msg: live::Msg<State>) {
        if let Inbox::Open(_, live) = &mut self.inbox {
            live.step(msg);
        }
    }

    fn end(&mut self, wait: ObjectKey, end: End) {
        self.step(live::Msg::End(wait, end));
    }

    pub(crate) fn heard(&mut self, spoken: Heard) {
        self.step(live::Msg::Heard(spoken));
        self.offer();
    }

    /// How many of this device's taps the box has answered.
    pub(crate) fn answered(&self) -> usize {
        let own = self.taps().into_iter().flat_map(|taps| taps.own.values());
        own.flatten()
            .filter_map(|(_, written)| written.standing.others.get(SERVER))
            .filter(|said| matches!(said, Said::Has | Said::Refused { .. }))
            .count()
    }

    /// Whether a tap waits for the store to hold what its card was drawn from: this page alone has it.
    fn unwritten(&self) -> bool {
        self.making
            .values()
            .any(|making| matches!(making, Making::Waiting(..)))
    }

    /// What the person has to know of the taps that wait, at the foot of the page.
    pub(crate) fn foot<M>(&self) -> Node<M> {
        let words = match &self.inbox {
            Inbox::Away => None,
            Inbox::Unread(words) => Some(words.as_str()),
            Inbox::Open(_, live) => match live.known() {
                Err(words) => Some(words),
                Ok(known) if known.taps.network == Network::Offline && self.unwritten() => {
                    Some(viewtree::gap::OFFLINE_UNKEPT)
                }
                Ok(_) => live.waits(),
            },
        };
        pinned(words.map(|words| view! { P "offline" [words] }))
    }
}

/// What a holder of the part said.
pub type Heard = Spoken<Objects>;

/// A page whose model holds the shared part.
pub trait Shares: Program {
    fn shared(m: &mut Self::Model) -> &mut Shared;
    fn unheard(m: &Self::Model) -> &Shared;

    /// What the page does once a holder of the part has spoken.
    fn heard(m: &mut Self::Model, spoken: Heard) -> Vec<Self::Effect>;
}

/// A page with the shared part beside its own readings: the page's own program, and the talk with the part's holders.
pub struct Sharing<P>(std::convert::Infallible, std::marker::PhantomData<P>);

/// What goes to the device or the box.
type Letters = <Held as viewtree::replica::Store>::Letter;

/// The Inbox's objects as the device or the box gives them.
type Objects = <Held as viewtree::replica::Store>::Answer;

#[derive(Debug, Clone)]
pub enum Msg<M> {
    Page(M),
    Heard(Box<Heard>),
    Ends(ObjectKey, End),
}

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Sub<S> {
    Page(S),
    Shared(Box<live::Source<Letters>>),
}

impl<P: Shares<Msg: 'static>> Program for Sharing<P> {
    type Model = P::Model;
    type Msg = Msg<P::Msg>;
    type Effect = P::Effect;
    type Flags = P::Flags;
    type Slot = Slot<P::Slot>;
    type Sub = Sub<P::Sub>;

    fn init(flags: P::Flags) -> (P::Model, Vec<P::Effect>) {
        P::init(flags)
    }

    fn update(m: &mut P::Model, msg: Self::Msg) -> Vec<P::Effect> {
        match msg {
            Msg::Page(msg) => return P::update(m, msg),
            Msg::Heard(spoken) => return P::heard(m, *spoken),
            Msg::Ends(wait, end) => P::shared(m).end(wait, end),
        }
        Vec::new()
    }

    fn view(m: &P::Model) -> Node<Self::Msg> {
        P::view(m).map(Msg::Page)
    }

    fn holds(msg: &Self::Msg) -> Option<Source<Self::Slot>> {
        match msg {
            Msg::Page(msg) => P::holds(msg).map(|source| match source {
                Source::Context => Source::Context,
                Source::Slot(slot) => Source::Slot(Slot::Asked(slot)),
            }),
            Msg::Heard(_) | Msg::Ends(..) => None,
        }
    }

    fn sealed(m: &P::Model) -> Sealed {
        let shared = P::unheard(m).live().map(Live::sealed).unwrap_or_default();
        P::sealed(m).and(shared)
    }

    fn subscriptions(m: &P::Model) -> Subs<Self::Slot, Self::Sub> {
        let page = P::subscriptions(m).map(Slot::Asked, Sub::Page);
        let shared = P::unheard(m).live().map(Live::sources).unwrap_or_default();
        let shared = shared.map(Slot::Live, |source| Sub::Shared(Box::new(source)));
        page.iter()
            .chain(shared.iter())
            .map(|(slot, source)| (slot.clone(), source.clone()))
            .collect()
    }
}

fn asked<A>(slot: Option<Slot<A>>) -> Option<A> {
    match slot {
        Some(Slot::Asked(ask)) => Some(ask),
        Some(Slot::Live(_)) | None => None,
    }
}

fn held<A>(slot: Option<Slot<A>>) -> Option<live::Slot> {
    match slot {
        Some(Slot::Live(slot)) => Some(slot),
        Some(Slot::Asked(_)) | None => None,
    }
}

/// The wait that a notice stands for. No tap goes out before its wait is over, so none is undone with a write of its own.
fn wait(slot: Option<live::Slot>) -> Option<ObjectKey> {
    match slot {
        Some(live::Slot::Waits(wait)) => Some(wait),
        Some(live::Slot::Undo(_) | live::Slot::Store(_)) | None => None,
    }
}

fn said<M>(heard: Heard) -> Msg<M> {
    Msg::Heard(Box::new(heard))
}

impl<P: Shares<Msg: 'static> + Hosted> Hosted for Sharing<P> {
    type Told = P::Told;
    fn told(effect: P::Effect, mut ask: impl FnMut(Self::Slot) -> Handle) -> P::Told {
        P::told(effect, |slot| ask(Slot::Asked(slot)))
    }

    type Input = Input<Pressed<P::Input>>;
    fn input(
        input: Self::Input,
        ask: impl FnOnce(Handle) -> Option<Self::Slot>,
    ) -> Option<Self::Msg> {
        match input.heard() {
            Ok((handle, heard)) => held(ask(handle))?.hears(heard).map(said),
            Err(Pressed::Offer(Offer::Undo { ask: handle })) => {
                wait(held(ask(handle))).map(|wait| Msg::Ends(wait, End::Back))
            }
            Err(Pressed::Offer(Offer::Waited { ask: handle })) => {
                wait(held(ask(handle))).map(|wait| Msg::Ends(wait, End::Out))
            }
            Err(Pressed::Page(input)) => {
                P::input(input, |handle| asked(ask(handle))).map(Msg::Page)
            }
        }
    }

    type Reply = Reply<P::Reply>;
    fn reply(
        reply: Self::Reply,
        text: Vec<u8>,
        ask: impl FnOnce(Handle) -> Option<Self::Slot>,
    ) -> Option<Self::Msg> {
        match reply.stored() {
            Ok((handle, _)) => held(ask(handle))?.hears(live::Heard::read(&text)).map(said),
            Err(reply) => P::reply(reply, text, |handle| asked(ask(handle))).map(Msg::Page),
        }
    }

    fn rehearsal() -> Option<&'static str> {
        P::rehearsal()
    }
}
