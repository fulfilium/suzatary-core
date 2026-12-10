//! The pull machine's laws, over a simulated box and a simulated device of two tabs that share one
//! log. The box grows, loses its state, answers late, twice, not at all, with objects that do not
//! read, with bytes that do not parse, or with a piece that moves nothing. The log keeps an
//! identity, places, a snapshot and its own frames per tab, as `replicalog.ts` does: another tab's
//! frames arrive by a wake (which can be lost), a compaction or a reset can find the log behind,
//! the device can fail to keep a frame or lose a log's early frames, the host can fail any effect
//! the machine waits on, the store's own work can fail, a timer can fire after it was cleared, and
//! a tab can leave and load again. Every act may come in any phase, a reset among them, and the
//! clock jumps.
//!
//! (a) The heads a pull rests at are a whole pull's, whatever the division into pieces and the
//!     order things come in; every landing holds the pieces it lands; a pull that ends whole holds
//!     the heads its last answer named; and after the calm each tab holds all the log holds and the
//!     log is one snapshot.
//! (b) An answer whose objects do not read is held and said, and no ask follows it until the box's
//!     heads move, the store is reset, or the page loads again; heads the box named while that
//!     pull ran, other than the refused answer's and not held, are asked at once.
//! (c) The machine stops: the asks of one pull are bounded by what the box holds, a calm world
//!     brings it to rest, and no one waiting on a pull is left waiting.
//! (e) Two tabs that hear the same events decide the same effects.
//! (f) The step is total: an event that cannot follow a state is named, and moves nothing; a timer
//!     that fired after it was cleared or armed again is no such event, and moves nothing.
//! Beside them: a start-over says `Replaced`, and `ever_whole` is false until the next whole pull;
//! a cut pull waits 2 s, doubling to a minute; the box's copy is closed, so `Open` is never said.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::event::Hash;
use proptest::prelude::*;
use proptest::test_runner::FileFailurePersistence;

use suzatary_store::replica::held::{Node, Said as BoxSaid};
use suzatary_store::replica::objects::NoKeys;
use suzatary_store::replica::pull::{
    AGAIN_FIRST_MS, AGAIN_MOST_MS, Appended, Arming, Effect, Ended, Event, Failure, Folded, Logged,
    Pull, Said, Settles, Shape, Timer, Took, Worked,
};
use suzatary_store::replica::pulled::{Ask, Piece, Pulled, Since};
use suzatary_store::replica::pulling::{Delta, Lands, Pulling};
use suzatary_store::wire::store::SinceRead;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Bare {
    name: Hash,
    rests_on: Vec<Hash>,
}

impl Node for Bare {
    fn name(&self) -> &Hash {
        &self.name
    }
    fn rests_on(&self) -> &[Hash] {
        &self.rests_on
    }
    fn prodrome(&self) -> Option<&Hash> {
        None
    }
}

fn name(i: usize) -> Hash {
    Hash::new(format!("{i:064x}")).expect("64 hex")
}

#[derive(Debug, Clone)]
enum Answer {
    Said(BoxSaid<Bare>),
    Garbled,
}

type Rows = Pulling<Bare, NoKeys>;
type Step = Delta<Bare, NoKeys>;

#[derive(Debug, Clone, PartialEq)]
struct Device {
    rows: Rows,
    lands: Lands,
}

impl Pulled for Device {
    type Answer = Answer;
    type Step = Step;
    type Refused = &'static str;

    fn since(&self) -> Since {
        Since::of(self.rows.holding().replica().frontier().digest())
    }
    fn heads(&self) -> BTreeSet<Hash> {
        self.rows.holding().replica().read().heads()
    }
    fn generation(&self) -> u64 {
        self.rows
            .landed()
            .generation()
            .max(self.rows.pending().generation())
    }
    fn behind(&self, heads: &BTreeSet<Hash>) -> bool {
        self.rows.holding().replica().read().behind(heads)
    }
    fn overtaken(&self, epoch: u64) -> bool {
        self.rows.overtaken(epoch)
    }
    fn went_back(&self, epoch: u64) -> bool {
        self.rows.went_back(epoch)
    }
    fn closed(&self) -> bool {
        self.rows.closed(self.lands)
    }
    fn piece(&mut self, answer: Answer, at: u64) -> Result<Step, &'static str> {
        match answer {
            Answer::Said(said) => Ok(self.rows.piece(said, NoKeys, at)),
            Answer::Garbled => Err("the answer does not read"),
        }
    }
    fn land(&mut self) -> Step {
        self.rows.land()
    }
    fn start_over(&mut self) -> Step {
        self.rows.start_over()
    }
}

/// The box: nodes `0..held`, each resting on some earlier ones, under an epoch; every frontier
/// it named, by digest, until it loses its state.
#[derive(Debug, Clone)]
struct Box_ {
    parents: Vec<Vec<usize>>,
    held: usize,
    epoch: u64,
    named: BTreeMap<Hash, BTreeSet<usize>>,
    next: usize,
}

impl Box_ {
    fn new(parents: Vec<Vec<usize>>, held: usize) -> Self {
        Box_ {
            parents,
            held,
            epoch: 1,
            named: BTreeMap::new(),
            next: 0,
        }
    }

    /// One set has one digest while the box keeps its state, as the box's own digest does.
    fn digest(&mut self, have: &BTreeSet<usize>) -> Hash {
        if let Some((d, _)) = self.named.iter().find(|(_, set)| *set == have) {
            return *d;
        }
        self.next += 1;
        // Above every node's name, so no digest is a node's.
        let digest = name(1_000_000 + self.next);
        self.named.insert(digest, have.clone());
        digest
    }

    /// An answer that moves nothing: the frontier asked from named again, whatever is behind it.
    fn stuck(&mut self, ask: &Ask) -> Piece<Answer> {
        let mut piece = self.answer(ask, 0);
        let known = match ask {
            Ask::From(Since::Nothing) => BTreeSet::new(),
            Ask::From(Since::Named(d)) => self.named.get(d).cloned().unwrap_or_default(),
            Ask::Tips(tips) => self.closure(tips),
        };
        let digest = self.digest(&known);
        if let Answer::Said(said) = &mut piece.answer {
            said.nodes.clear();
            said.digest = digest;
            said.count = u64::try_from(known.len()).expect("small");
        }
        piece.rest = piece.rest.max(1);
        piece
    }

    fn heads(&self) -> BTreeSet<Hash> {
        let rested: BTreeSet<usize> = (0..self.held)
            .flat_map(|i| self.parents[i].iter().copied())
            .collect();
        (0..self.held)
            .filter(|i| !rested.contains(i))
            .map(name)
            .collect()
    }

    fn node(&self, i: usize) -> Bare {
        Bare {
            name: name(i),
            rests_on: self.parents[i].iter().map(|p| name(*p)).collect(),
        }
    }

    /// The nodes the tips it holds rest on, the tips included.
    fn closure(&self, tips: &BTreeSet<Hash>) -> BTreeSet<usize> {
        let mut closed = BTreeSet::new();
        let mut open: Vec<usize> = (0..self.held)
            .filter(|i| tips.contains(&name(*i)))
            .collect();
        while let Some(i) = open.pop() {
            if closed.insert(i) {
                open.extend(self.parents[i].iter().copied().filter(|p| *p < self.held));
            }
        }
        closed
    }

    /// As the box answers: a digest it let go sends nothing, and tips are read as unknown too.
    fn answer(&mut self, ask: &Ask, budget: usize) -> Piece<Answer> {
        let (known, read) = match ask {
            Ask::From(Since::Nothing) => (BTreeSet::new(), SinceRead::Known),
            Ask::From(Since::Named(d)) => match self.named.get(d) {
                Some(set) => (set.clone(), SinceRead::Known),
                None => (BTreeSet::new(), SinceRead::Unknown),
            },
            Ask::Tips(tips) => (self.closure(tips), SinceRead::Unknown),
        };
        let withheld = matches!(ask, Ask::From(_)) && read == SinceRead::Unknown;
        let missing: Vec<usize> = (0..self.held)
            .filter(|i| !known.contains(i) && !withheld)
            .collect();
        let taken: Vec<usize> = missing.iter().copied().take(budget.max(1)).collect();
        let mut have = known;
        have.extend(taken.iter().copied());
        let digest = self.digest(&have);
        let count = u64::try_from(have.len()).expect("small");
        let heads = self.heads();
        let rest = u64::try_from(missing.len() - taken.len()).expect("small");
        Piece {
            answer: Answer::Said(BoxSaid {
                heads: heads.clone(),
                geneses: BTreeSet::new(),
                epoch: self.epoch,
                nodes: taken.iter().map(|i| self.node(*i)).collect(),
                since: read,
                digest,
                count,
            }),
            epoch: self.epoch,
            since: read,
            rest,
            size: u64::try_from(missing.len()).expect("small"),
            weight: u64::try_from(taken.len()).expect("small"),
            heads,
        }
    }

    /// A lost state directory, or a rollback to fewer nodes: a later epoch, every frontier
    /// forgotten.
    fn lose(&mut self, keep: usize) {
        self.epoch += 1;
        self.named.clear();
        self.held = self.held.min(keep.max(1));
    }
}

/// The device's log, shared by its tabs: an identity, places, a snapshot through a place, frames.
#[derive(Debug, Clone)]
struct Log {
    id: u64,
    next_id: u64,
    top: u64,
    snapshot: Option<(u64, Rows)>,
    frames: BTreeMap<u64, Step>,
}

/// One tab's place in the log: through `after`, of the log named `id`, and its own frames.
#[derive(Debug, Clone, Default)]
struct Place {
    after: u64,
    id: u64,
    mine: BTreeSet<u64>,
}

impl Log {
    fn new() -> Self {
        Log {
            id: 1,
            next_id: 2,
            top: 0,
            snapshot: None,
            frames: BTreeMap::new(),
        }
    }

    fn goes_on(&self, p: &Place) -> bool {
        p.id == self.id
            && self.snapshot.as_ref().is_none_or(|(t, _)| *t <= p.after)
            && self.top >= p.after
    }

    fn whole(&self, p: &mut Place) -> Rows {
        let mut rows = self
            .snapshot
            .as_ref()
            .map_or_else(Rows::default, |(_, r)| r.clone());
        for d in self.frames.values() {
            rows.apply(d);
        }
        *p = Place {
            after: self.top,
            id: self.id,
            mine: BTreeSet::new(),
        };
        rows
    }

    fn append(&mut self, p: &mut Place, step: Step) -> Appended {
        self.top += 1;
        self.frames.insert(self.top, step);
        if self.id != p.id || self.top <= p.after {
            Appended::BeganAgain
        } else {
            p.mine.insert(self.top);
            Appended::Kept
        }
    }

    /// What `p` lacks, taken into `rows`: whether anything was.
    fn since(&self, p: &mut Place, rows: &mut Rows) -> Took {
        if !self.goes_on(p) {
            let whole = self.whole(p);
            rows.join(&whole);
            return Took::Frames;
        }
        let mut took = Took::Nothing;
        for (at, d) in self.frames.range(p.after + 1..) {
            if !p.mine.contains(at) {
                rows.apply(d);
                took = Took::Frames;
            }
        }
        p.after = self.top;
        took
    }

    fn compact(&mut self, p: &mut Place, rows: &mut Rows) -> Folded {
        if !self.goes_on(p) {
            return Folded::Behind;
        }
        self.since(p, rows);
        self.snapshot = Some((self.top, rows.clone()));
        self.frames.clear();
        p.after = self.top;
        p.mine.clear();
        Folded::Done
    }

    fn reset(&mut self, p: &mut Place, rows: &Rows) -> Logged {
        if !self.goes_on(p) {
            return Logged::Behind;
        }
        let after = p.after;
        self.frames
            .retain(|at, _| *at > after && !p.mine.contains(at));
        self.snapshot = Some((after, rows.clone()));
        self.id = self.next_id;
        self.next_id += 1;
        p.id = self.id;
        p.mine.clear();
        Logged::Done
    }

    /// The device lost the log's first frames while later ones stayed.
    fn clip(&mut self, k: usize) {
        let first: Vec<u64> = self.frames.keys().take(k).copied().collect();
        for at in first {
            self.frames.remove(&at);
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum TimerKey {
    Again,
    Quiet,
}

fn key(t: Timer) -> TimerKey {
    match t {
        Timer::Again => TimerKey::Again,
        Timer::Quiet => TimerKey::Quiet,
    }
}

/// Whether a pull runs (from `Began` to `Ended`), and the newest heads heard while it ran.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Run {
    Idle,
    Running(Option<BTreeSet<Hash>>),
}

/// What the laws hold of the last refusal: no ask while the heads it was refused at stand, or an
/// ask at once, since the box named other heads while that pull ran.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Refusal {
    Clear,
    Stands(BTreeSet<Hash>),
    Owes,
}

/// One tab: its machine, its replica, its place in the log, and what the laws watch of it.
#[derive(Debug, Clone)]
struct Tab {
    pull: Pull,
    device: Device,
    place: Place,
    asking: Option<Ask>,
    settling: bool,
    /// Each timer's arming, and the armings cleared or replaced that have not fired yet.
    armed: BTreeMap<TimerKey, Arming>,
    stale: Vec<(Timer, Arming)>,
    run: Run,
    wakes: usize,
    pending: usize,
    current: usize,
    last: Option<(Ask, Piece<Answer>)>,
    /// The nodes of the pieces kept since the last landing, each with its answer's epoch.
    unlanded: BTreeMap<Hash, u64>,
    answered_heads: BTreeSet<Hash>,
    refusal: Refusal,
    asks_this_pull: usize,
    cuts: u32,
    ended: Vec<Ended>,
    /// Events an effect caused, stepped once the effects before them are performed.
    queue: std::collections::VecDeque<Event<Answer>>,
    draining: bool,
    /// The generation the tab last said: a later one must be said, by `Replaced`.
    known: u64,
    /// An append found the log begun again under the tab, and the tab has not read it since.
    unread_log: bool,
}

impl Tab {
    fn new(shape: Shape, rows: Rows, place: Place) -> Self {
        Tab {
            pull: Pull::new(shape),
            device: Device {
                rows,
                lands: shape.lands,
            },
            place,
            asking: None,
            settling: false,
            armed: BTreeMap::new(),
            stale: Vec::new(),
            run: Run::Idle,
            wakes: 0,
            pending: 0,
            current: 0,
            last: None,
            unlanded: BTreeMap::new(),
            answered_heads: BTreeSet::new(),
            refusal: Refusal::Clear,
            asks_this_pull: 0,
            cuts: 0,
            ended: Vec::new(),
            queue: std::collections::VecDeque::new(),
            draining: false,
            known: 0,
            unread_log: false,
        }
    }

    fn generation(&self) -> u64 {
        self.device
            .rows
            .landed()
            .generation()
            .max(self.device.rows.pending().generation())
    }

    /// A box that lost its state answers in a later epoch, which keeps no node of an earlier one.
    fn landed_holds_its_epoch(&self) -> bool {
        let landed = self.device.rows.landed().replica();
        self.unlanded
            .iter()
            .all(|(n, epoch)| *epoch < landed.epoch() || landed.contains(n))
    }
}

/// The effects a host performs by IO, any of which can fail.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Io {
    CatchUp,
    Ask,
    Keep,
    Settle,
    Compact,
}

#[derive(Debug, Clone)]
enum Act {
    Deliver(usize),
    Garble,
    Unparsed,
    Stuck(usize),
    Fail,
    Twice,
    Settle,
    SettleFails,
    Due(Timer),
    /// A timer fires that was cleared or armed again after it fired.
    Late,
    /// The host fails the next effect of this kind.
    Throw(Io),
    Hide,
    Wake,
    LoseWake,
    Compact,
    Reset,
    Leave,
    Clip(usize),
    Grow(usize),
    Lose(usize),
    Hear,
    Want,
    Jump(u64),
    NotKeep,
}

fn act() -> impl Strategy<Value = (usize, Act)> {
    let a = prop_oneof![
        8 => (1usize..5).prop_map(Act::Deliver),
        1 => Just(Act::Garble),
        1 => Just(Act::Unparsed),
        1 => (1usize..40).prop_map(Act::Stuck),
        2 => Just(Act::Fail),
        1 => Just(Act::Twice),
        3 => Just(Act::Settle),
        1 => Just(Act::SettleFails),
        2 => Just(Act::Due(Timer::Again)),
        1 => Just(Act::Due(Timer::Quiet)),
        2 => Just(Act::Late),
        1 => prop_oneof![
            Just(Io::CatchUp),
            Just(Io::Ask),
            Just(Io::Keep),
            Just(Io::Settle),
            Just(Io::Compact)
        ]
        .prop_map(Act::Throw),
        1 => Just(Act::Hide),
        2 => Just(Act::Wake),
        1 => Just(Act::LoseWake),
        1 => Just(Act::Compact),
        2 => Just(Act::Reset),
        1 => Just(Act::Leave),
        1 => (1usize..4).prop_map(Act::Clip),
        2 => (1usize..4).prop_map(Act::Grow),
        1 => (0usize..12).prop_map(Act::Lose),
        2 => Just(Act::Hear),
        2 => Just(Act::Want),
        1 => any::<u64>().prop_map(Act::Jump),
        1 => Just(Act::NotKeep),
    ];
    (0usize..2, a)
}

/// Each node rests on up to two earlier ones.
fn dag() -> impl Strategy<Value = Vec<Vec<usize>>> {
    prop::collection::vec((any::<u8>(), any::<u8>(), 0u8..3), 1..24).prop_map(|picks| {
        picks
            .into_iter()
            .enumerate()
            .map(|(i, (a, b, n))| {
                if i == 0 {
                    return Vec::new();
                }
                let mut ps: Vec<usize> = [a, b]
                    .iter()
                    .take(usize::from(n))
                    .map(|x| usize::from(*x) % i)
                    .collect();
                ps.sort_unstable();
                ps.dedup();
                ps
            })
            .collect()
    })
}

fn shape() -> impl Strategy<Value = Shape> {
    prop_oneof![
        Just(Shape {
            lands: Lands::Whole,
            settles: Settles::Never
        }),
        Just(Shape {
            lands: Lands::ByPiece,
            settles: Settles::Around
        }),
        Just(Shape {
            lands: Lands::ByPiece,
            settles: Settles::Never
        }),
    ]
}

/// Two tabs over the box and one log, and what the laws found.
struct World {
    shape: Shape,
    tabs: [Tab; 2],
    log: Log,
    boxed: Box_,
    at: u64,
    not_keep: bool,
    lossy: bool,
    /// A catch-up failed on the host.
    thrown: bool,
    /// The tab whose next effect of this kind fails on the host.
    throw: Option<(usize, Io)>,
    stuck: usize,
    heard: BTreeSet<Hash>,
    most_asks: usize,
    disturbed: usize,
    effects: Vec<String>,
    broken: Vec<String>,
}

impl World {
    fn new(shape: Shape, boxed: Box_) -> Self {
        let tab = Tab::new(shape, Rows::default(), Place::default());
        let mut w = World {
            shape,
            tabs: [tab.clone(), tab],
            log: Log::new(),
            boxed,
            at: 1,
            not_keep: false,
            lossy: false,
            thrown: false,
            throw: None,
            stuck: 0,
            heard: BTreeSet::new(),
            most_asks: 0,
            disturbed: 0,
            effects: Vec::new(),
            broken: Vec::new(),
        };
        for t in 0..2 {
            w.tabs[t].place.id = w.log.id;
            w.report(t, Event::Restored(Took::Nothing));
            w.want(t);
        }
        w
    }

    fn broke(&mut self, law: String) {
        self.broken.push(law);
    }

    fn want(&mut self, t: usize) {
        self.tabs[t].pending += 1;
        self.report(t, Event::Want);
    }

    /// `event` stepped for tab `t`, and each effect performed in order; an event an effect causes
    /// is stepped after the effects of the step that caused it, as the host does.
    fn report(&mut self, t: usize, event: Event<Answer>) {
        self.tabs[t].queue.push_back(event);
        if self.tabs[t].draining {
            return;
        }
        self.tabs[t].draining = true;
        while let Some(e) = self.tabs[t].queue.pop_front() {
            self.step(t, e);
        }
        self.tabs[t].draining = false;
    }

    fn step(&mut self, t: usize, event: Event<Answer>) {
        let before = (self.tabs[t].pull.clone(), self.tabs[t].device.clone());
        let late = matches!(&event, Event::Due(timer, arming)
            if self.tabs[t].armed.get(&key(*timer)) != Some(arming));
        let tab = &mut self.tabs[t];
        let stepped = tab.pull.step(&mut tab.device, event);
        if late && !matches!(&stepped, Ok(effects) if effects.is_empty()) {
            self.broke("(f) a timer that fired after it was cleared moves nothing".into());
        }
        match stepped {
            Err(_) => {
                if (self.tabs[t].pull.clone(), self.tabs[t].device.clone()) != before {
                    self.broke("(f) an unexpected event moved something".into());
                }
            }
            Ok(effects) => {
                let replaced = effects.iter().rposition(|e| *e == Effect::Replaced);
                let whole = effects
                    .iter()
                    .rposition(|e| matches!(e, Effect::Ended(Ended::Whole(_))));
                if replaced.is_some() {
                    let generation = self.tabs[t].generation();
                    if generation <= self.tabs[t].known {
                        self.broke("only a start-over says Replaced".into());
                    }
                    self.tabs[t].known = generation;
                }
                if replaced > whole && self.tabs[t].pull.ever_whole() {
                    self.broke("no pull is whole since a start-over until one ends whole".into());
                }
                for effect in effects {
                    self.perform(t, effect);
                }
            }
        }
    }

    /// Whether `effect` failed on the host, which reported the event that says so.
    fn thrown_at(&mut self, t: usize, effect: &Effect<Step>) -> bool {
        // Each effect the host performs by IO can fail; the owner's reset failing is said, which
        // the laws read as a fault, so it is not thrown. Each names the event that reports it.
        let io = match effect {
            Effect::CatchUp => Some(Io::CatchUp),
            Effect::Ask(_) => Some(Io::Ask),
            Effect::Keep(_) | Effect::Piece(_) => Some(Io::Keep),
            Effect::Settle(_) => Some(Io::Settle),
            Effect::Compact => Some(Io::Compact),
            Effect::Moved(_)
            | Effect::ResetLog
            | Effect::Unread(_)
            | Effect::Say(_)
            | Effect::Bar(_)
            | Effect::Began
            | Effect::Landed(_)
            | Effect::Replaced
            | Effect::Ended(_)
            | Effect::Wait(..)
            | Effect::Clear(_) => None,
        };
        if io.is_some() && self.throw == io.map(|io| (t, io)) {
            self.throw = None;
            if let Effect::Ask(_) = effect {
                self.tabs[t].refusal = Refusal::Clear;
            }
            if let Effect::Piece(step) = effect {
                self.noted(t, step);
            }
            let Some(failure) = effect.failure() else {
                self.broke(format!("(f) the failure of {effect:?} reports an event"));
                return true;
            };
            if matches!(failure, Failure::Keep | Failure::CatchUp | Failure::Compact) {
                self.lossy = true;
            }
            self.thrown |= failure == Failure::CatchUp;
            self.report(t, failure.event("thrown".into()));
            return true;
        }
        false
    }

    fn perform(&mut self, t: usize, effect: Effect<Step>) {
        self.effects.push(format!("{t} {effect:?}"));
        if self.thrown_at(t, &effect) {
            return;
        }
        match effect {
            Effect::CatchUp => {
                let tab = &mut self.tabs[t];
                tab.unread_log = false;
                let took = self.log.since(&mut tab.place, &mut tab.device.rows);
                // Another tab's landing takes the place of this tab's pieces not landed.
                let pending = tab.device.rows.pending().replica();
                tab.unlanded.retain(|n, _| pending.contains(n));
                self.report(t, Event::CaughtUp(took));
            }
            Effect::Ask(since) => {
                if matches!(self.tabs[t].refusal, Refusal::Stands(_)) {
                    self.broke("(b) no ask follows a refusal while the box's heads stand".into());
                }
                let tab = &mut self.tabs[t];
                tab.refusal = Refusal::Clear;
                tab.asks_this_pull += 1;
                self.most_asks = self.most_asks.max(tab.asks_this_pull);
                tab.asking = Some(since);
            }
            Effect::Piece(step) => {
                self.noted(t, &step);
                self.keep(t, step);
            }
            Effect::Keep(step) => self.keep(t, step),
            Effect::ResetLog => {
                let tab = &mut self.tabs[t];
                let logged = self.log.reset(&mut tab.place, &tab.device.rows);
                self.report(t, Event::ResetLogged(logged));
            }
            Effect::Compact => {
                let tab = &mut self.tabs[t];
                let folded = self.log.compact(&mut tab.place, &mut tab.device.rows);
                self.report(t, Event::Compacted(folded));
            }
            Effect::Say(Said::Open) => {
                self.broke("the box's copy is closed: Open is never said".into());
            }
            // A catch-up that failed leaves the log unread, and the reset behind it.
            Effect::Say(Said::Reset(Some(why))) if !self.thrown => {
                self.broke(format!(
                    "a reset no tab writes between the tries of is kept, not: {why}"
                ));
            }
            Effect::Settle(_) => self.tabs[t].settling = true,
            Effect::Began => {
                let tab = &mut self.tabs[t];
                tab.current += tab.pending;
                tab.pending = 0;
                tab.asks_this_pull = 0;
                tab.run = Run::Running(None);
            }
            Effect::Landed(_) => {
                let tab = &self.tabs[t];
                if !tab.landed_holds_its_epoch() {
                    self.broke("a landing holds every piece of its epoch it lands".into());
                }
                self.tabs[t].unlanded.clear();
            }
            Effect::Replaced => self.tabs[t].unlanded.clear(),
            Effect::Ended(how) => self.ended(t, how),
            Effect::Wait(timer, ms, arming) => {
                if timer == Timer::Again {
                    let expected = (AGAIN_FIRST_MS << self.tabs[t].cuts.saturating_sub(1).min(10))
                        .min(AGAIN_MOST_MS);
                    if ms != expected {
                        self.broke(format!("a cut pull waits {expected} ms, not {ms}"));
                    }
                }
                let tab = &mut self.tabs[t];
                if let Some(was) = tab.armed.insert(key(timer), arming) {
                    tab.stale.push((timer, was));
                }
            }
            Effect::Clear(timer) => {
                let tab = &mut self.tabs[t];
                if let Some(was) = tab.armed.remove(&key(timer)) {
                    tab.stale.push((timer, was));
                }
            }
            Effect::Moved(_) | Effect::Unread(_) | Effect::Say(_) | Effect::Bar(_) => {}
        }
    }

    /// A piece the replica took, whether or not its frame is kept.
    fn noted(&mut self, t: usize, step: &Step) {
        if let Delta::Piece { row, .. } = step {
            let tab = &mut self.tabs[t];
            let epoch = row.replica().epoch();
            tab.unlanded
                .extend(row.replica().nodes().map(|n| (n.name, epoch)));
            if let Some(word) = row.replica().spoken() {
                tab.answered_heads.clone_from(&word.heads);
            }
        }
    }

    fn keep(&mut self, t: usize, step: Step) {
        if self.not_keep {
            self.not_keep = false;
            self.lossy = true;
            return self.report(t, Event::Appended(Appended::NotKept("full".into())));
        }
        let appended = self.log.append(&mut self.tabs[t].place, step);
        self.tabs[1 - t].wakes += 1;
        if appended == Appended::BeganAgain {
            self.tabs[t].unread_log = true;
            self.report(t, Event::Appended(appended));
        }
    }

    fn ended(&mut self, t: usize, how: Ended) {
        let tab = &mut self.tabs[t];
        tab.current = 0;
        tab.ended.push(how);
        let heard_while = match std::mem::replace(&mut tab.run, Run::Idle) {
            Run::Running(heard) => heard,
            Run::Idle => None,
        };
        match how {
            Ended::Whole(_) => {
                tab.cuts = 0;
                let unsaid = tab.generation() > tab.known;
                let behind = tab
                    .device
                    .rows
                    .landed()
                    .replica()
                    .read()
                    .behind(&tab.answered_heads);
                if unsaid {
                    self.broke(
                        "a pull ends whole only once every start-over under it is said".into(),
                    );
                }
                if behind {
                    self.broke(
                        "a pull that ends whole holds the heads its last answer named".into(),
                    );
                }
            }
            Ended::Cut => tab.cuts += 1,
            Ended::Refused => {
                let at = tab.last.as_ref().map(|(_, p)| p.heads.clone());
                let moved =
                    heard_while.is_some_and(|h| Some(&h) != at.as_ref() && tab.device.behind(&h));
                if moved {
                    tab.refusal = Refusal::Owes;
                } else if let (Refusal::Clear, Some(at)) = (&tab.refusal, at) {
                    tab.refusal = Refusal::Stands(at);
                }
            }
        }
    }

    fn deliver(&mut self, t: usize, asked: Ask, piece: Piece<Answer>) {
        let tab = &mut self.tabs[t];
        tab.asking = None;
        tab.last = Some((asked.clone(), piece.clone()));
        self.report(
            t,
            Event::Answered {
                asked,
                piece,
                at: self.at,
            },
        );
    }

    fn play(&mut self, t: usize, a: &Act) {
        match a {
            Act::Deliver(budget) => {
                if let Some(since) = self.tabs[t].asking.clone() {
                    let piece = self.boxed.answer(&since, *budget);
                    self.deliver(t, since, piece);
                }
            }
            Act::Garble => {
                if let Some(since) = self.tabs[t].asking.clone() {
                    let mut piece = self.boxed.answer(&since, 1);
                    piece.answer = Answer::Garbled;
                    self.deliver(t, since, piece);
                }
            }
            Act::Unparsed => {
                if let Some(asked) = self.tabs[t].asking.take() {
                    self.report(
                        t,
                        Event::Unread {
                            asked,
                            why: "not JSON".into(),
                        },
                    );
                }
            }
            Act::Stuck(n) => self.stuck = *n,
            Act::Fail => {
                if let Some(asked) = self.tabs[t].asking.take() {
                    self.report(t, Event::Failed { asked });
                }
            }
            Act::Twice => {
                if let Some((asked, piece)) = self.tabs[t].last.clone() {
                    self.report(
                        t,
                        Event::Answered {
                            asked,
                            piece,
                            at: self.at,
                        },
                    );
                }
            }
            Act::Settle => {
                if std::mem::take(&mut self.tabs[t].settling) {
                    self.report(t, Event::Settled(Worked::Done));
                }
            }
            Act::SettleFails => {
                if std::mem::take(&mut self.tabs[t].settling) {
                    self.report(t, Event::Settled(Worked::Failed("failed".into())));
                }
            }
            Act::Due(timer) => {
                if let Some(arming) = self.tabs[t].armed.get(&key(*timer)).copied() {
                    self.report(t, Event::Due(*timer, arming));
                    let tab = &mut self.tabs[t];
                    if tab.armed.get(&key(*timer)) == Some(&arming) {
                        tab.armed.remove(&key(*timer));
                    }
                }
            }
            Act::Late => {
                if !self.tabs[t].stale.is_empty() {
                    let (timer, arming) = self.tabs[t].stale.remove(0);
                    self.report(t, Event::Due(timer, arming));
                }
            }
            Act::Throw(io) => self.throw = Some((t, *io)),
            Act::Hide => self.report(t, Event::Hidden),
            Act::Wake => {
                if self.tabs[t].wakes > 0 {
                    self.tabs[t].wakes -= 1;
                    self.report(t, Event::Wake);
                }
            }
            Act::LoseWake => self.tabs[t].wakes = self.tabs[t].wakes.saturating_sub(1),
            Act::Compact => self.report(t, Event::Compact),
            Act::Reset => self.reset(t),
            Act::Leave => self.leave(t),
            Act::Clip(k) => {
                self.log.clip(*k);
                self.lossy = true;
            }
            Act::Grow(n) => self.boxed.held = (self.boxed.held + n).min(self.boxed.parents.len()),
            Act::Lose(keep) => {
                self.disturbed += 1;
                self.boxed.lose(*keep);
                self.heard.clear();
            }
            Act::Hear => self.hear(t),
            Act::Want => self.want(t),
            Act::Jump(at) => self.at = *at,
            Act::NotKeep => self.not_keep = true,
        }
    }

    fn reset(&mut self, t: usize) {
        self.disturbed += 1;
        self.tabs[t].refusal = Refusal::Clear;
        self.tabs[t].pending += 1;
        self.report(t, Event::Reset);
    }

    fn hear(&mut self, t: usize) {
        let heads = self.boxed.heads();
        let tab = &mut self.tabs[t];
        if matches!(&tab.refusal, Refusal::Stands(at) if *at != heads) && tab.device.behind(&heads)
        {
            tab.refusal = Refusal::Clear;
        }
        if let Run::Running(heard) = &mut tab.run {
            *heard = Some(heads.clone());
        }
        self.heard.clone_from(&heads);
        self.report(t, Event::Heard(heads));
    }

    /// The page closed and loaded again: a fresh machine over what the log holds; what was out
    /// is lost, and nobody waits on the old page.
    fn leave(&mut self, t: usize) {
        let mut place = Place::default();
        let rows = self.log.whole(&mut place);
        let took = if rows == Rows::default() {
            Took::Nothing
        } else {
            Took::Frames
        };
        let draining = self.tabs[t].draining;
        self.tabs[t] = Tab::new(self.shape, rows, place);
        self.tabs[t].draining = draining;
        self.tabs[t].known = self.tabs[t].generation();
        self.disturbed += 1;
        self.report(t, Event::Restored(took));
        self.want(t);
    }

    /// The tab's next thing to do in a calm world, if any.
    fn calm_step(&mut self, t: usize) -> bool {
        if let Some(since) = self.tabs[t].asking.clone() {
            let piece = if self.stuck > 0 {
                self.stuck -= 1;
                self.boxed.stuck(&since)
            } else {
                self.boxed.answer(&since, 3)
            };
            self.deliver(t, since, piece);
        } else if self.tabs[t].settling {
            self.play(t, &Act::Settle);
        } else if self.tabs[t].wakes > 0 {
            self.play(t, &Act::Wake);
        } else if self.tabs[t].armed.contains_key(&TimerKey::Again) {
            self.play(t, &Act::Due(Timer::Again));
        } else if self.tabs[t].ended.last() == Some(&Ended::Refused) {
            self.reset(t);
        } else if self.tabs[t].device.behind(&self.boxed.heads()) {
            self.hear(t);
        } else {
            return false;
        }
        true
    }

    /// A world that answers every ask and fires every timer, a box stuck for its first answers,
    /// until both tabs rest at the box's heads, and the quiet compacts the log.
    fn calm(&mut self) -> Result<(), String> {
        for t in 0..2 {
            self.want(t);
        }
        for _ in 0..1600 {
            if self.calm_step(0) || self.calm_step(1) {
                continue;
            }
            for t in 0..2 {
                if self.tabs[t].device.behind(&self.heard) {
                    return Err("rested behind heads it heard".into());
                }
            }
            if let Some(t) = (0..2).find(|t| self.tabs[*t].armed.contains_key(&TimerKey::Quiet)) {
                self.play(t, &Act::Due(Timer::Quiet));
                continue;
            }
            return Ok(());
        }
        Err("did not rest".into())
    }
}

fn landed_heads(rows: &Rows) -> BTreeSet<Hash> {
    rows.landed().replica().read().heads()
}

fn whole_pull(boxed: &Box_, lands: Lands) -> BTreeSet<Hash> {
    let mut b = boxed.clone();
    b.named.clear();
    let mut device = Device {
        rows: Rows::default(),
        lands,
    };
    let piece = b.answer(&Ask::From(Since::Nothing), usize::MAX);
    let Answer::Said(said) = piece.answer else {
        unreachable!("the box garbles nothing it is not told to")
    };
    device.rows.piece(said, NoKeys, 1);
    device.rows.land();
    landed_heads(&device.rows)
}

fn world(shape: Shape, parents: Vec<Vec<usize>>, start: usize, script: &[(usize, Act)]) -> World {
    let held = start.min(parents.len());
    let mut w = World::new(shape, Box_::new(parents, held));
    for (t, a) in script {
        w.play(*t, a);
    }
    w
}

/// What the laws hold where the script ends: no one waits on a tab that has nothing under way
/// that will answer them, and a tab at rest has read a log that began again under it.
fn at_rest(w: &World) -> Vec<String> {
    let mut broken = Vec::new();
    for (t, tab) in w.tabs.iter().enumerate() {
        let under_way =
            tab.asking.is_some() || tab.settling || tab.armed.contains_key(&TimerKey::Again);
        if tab.pending + tab.current > 0 && !under_way {
            broken.push(format!(
                "(c) tab {t} leaves {} waiting with nothing under way",
                tab.pending + tab.current
            ));
        }
        if tab.refusal == Refusal::Owes {
            broken.push(format!(
                "(b) tab {t} refused under heads older than the box named while it ran, and \
                 asked nothing again"
            ));
        }
        // A catch-up that failed on the host leaves the log unread, and says so.
        if tab.unread_log && !under_way && !w.thrown {
            broken.push(format!(
                "tab {t} rests without reading a log that began again under it"
            ));
        }
    }
    broken
}

/// What the laws hold after the calm, each a sentence; none where every one holds.
fn after_calm(w: &mut World) -> Vec<String> {
    let mut broken = std::mem::take(&mut w.broken);
    broken.extend(at_rest(w));
    if let Err(e) = w.calm() {
        broken.push(format!("(c) a calm world brings the pull to rest: {e}"));
    }
    broken.append(&mut w.broken);
    let whole = whole_pull(&w.boxed, w.shape.lands);
    for (t, tab) in w.tabs.iter().enumerate() {
        if landed_heads(&tab.device.rows) != whole
            || landed_heads(&tab.device.rows) != w.boxed.heads()
        {
            broken.push(format!("(a) tab {t} rests at a whole pull's heads"));
        }
        if tab.pending + tab.current > 0 {
            broken.push(format!(
                "(c) tab {t} leaves {} waiting",
                tab.pending + tab.current
            ));
        }
        let mut joined = tab.device.rows.clone();
        let mut place = Place::default();
        joined.join(&w.log.whole(&mut place));
        if !w.lossy && joined != tab.device.rows {
            broken.push(format!("tab {t} holds all the device's log holds"));
        }
    }
    if !w.lossy && !w.log.frames.is_empty() {
        broken.push("after the quiet the log is one snapshot".into());
    }
    let bound = w.boxed.parents.len() + 2 + 2 * w.disturbed;
    if w.most_asks > bound {
        broken.push(format!(
            "(c) {} asks in one pull, over {bound}",
            w.most_asks
        ));
    }
    broken
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 512,
        failure_persistence: Some(Box::new(FileFailurePersistence::Direct("tests/pull.proptest-regressions"))),
        ..ProptestConfig::default()
    })]

    #[test]
    fn law_a_pulls_reach_a_whole_pulls_heads_and_settle_every_wait(
        shape in shape(),
        parents in dag(),
        start in 1usize..24,
        script in prop::collection::vec(act(), 0..60),
    ) {
        let mut w = world(shape, parents, start, &script);
        let broken = after_calm(&mut w);
        prop_assert!(broken.is_empty(), "{broken:?}");
    }

    #[test]
    fn law_e_two_tabs_decide_alike(
        shape in shape(),
        parents in dag(),
        script in prop::collection::vec(act(), 0..60),
    ) {
        let n = parents.len();
        let one = world(shape, parents.clone(), n, &script);
        let two = world(shape, parents, n, &script);
        prop_assert_eq!(&one.effects, &two.effects);
    }

    #[test]
    fn law_f_every_event_has_an_answer(
        shape in shape(),
        parents in dag(),
        script in prop::collection::vec(act(), 0..40),
        probes in prop::collection::vec(0usize..16, 1..16),
    ) {
        let n = parents.len();
        let w = world(shape, parents, n, &script);
        for p in probes {
            let tab = &w.tabs[0];
            let mut pull = tab.pull.clone();
            let mut device = tab.device.clone();
            let since = Ask::From(device.since());
            let event = match p {
                0 => Event::Restored(Took::Frames),
                1 => Event::CaughtUp(Took::Frames),
                2 => Event::Want,
                3 => Event::Heard(w.boxed.heads()),
                4 => Event::Wake,
                5 => Event::Answered { asked: since.clone(), piece: w.boxed.clone().answer(&since, 2), at: 0 },
                6 => Event::Failed { asked: since },
                7 => Event::Unread { asked: since, why: "x".into() },
                8 => Event::Settled(Worked::Done),
                9 => Event::Appended(Appended::BeganAgain),
                10 => Event::Due(Timer::Again, Arming(0)),
                11 => Event::Compacted(Folded::Behind),
                12 => Event::Reset,
                13 => Event::ResetLogged(Logged::Behind),
                14 => Event::Compact,
                _ => Event::Hidden,
            };
            if pull.step(&mut device, event).is_err() {
                prop_assert_eq!((&pull, &device), (&tab.pull, &tab.device));
            }
        }
    }
}

/// A replica whose box copy is not closed under its parents.
struct Open;

impl Pulled for Open {
    type Answer = ();
    type Step = ();
    type Refused = &'static str;

    fn since(&self) -> Since {
        Since::Nothing
    }
    fn heads(&self) -> BTreeSet<Hash> {
        BTreeSet::new()
    }
    fn generation(&self) -> u64 {
        0
    }
    fn behind(&self, _: &BTreeSet<Hash>) -> bool {
        false
    }
    fn overtaken(&self, _: u64) -> bool {
        false
    }
    fn went_back(&self, _: u64) -> bool {
        false
    }
    fn closed(&self) -> bool {
        false
    }
    fn piece(&mut self, (): (), _: u64) -> Result<(), &'static str> {
        Err("no piece")
    }
    fn land(&mut self) {}
    fn start_over(&mut self) {}
}

/// Pulling a store whose box copy is not closed whole at every open is what the fact kept across loads prevents.
#[test]
fn a_store_found_open_by_an_earlier_load_is_not_started_over_by_this_one() {
    let shape = Shape {
        lands: Lands::Whole,
        settles: Settles::Never,
    };
    let restored = |was_open: bool| {
        let mut pull = Pull::new(shape);
        if was_open {
            pull.step(&mut Open, Event::WasOpen)
                .expect("heard while restoring");
        }
        pull.step(&mut Open, Event::Restored(Took::Frames))
            .expect("restored")
    };
    assert!(
        restored(false)
            .iter()
            .any(|e| matches!(e, Effect::Replaced)),
        "an unclosed copy is started over once"
    );
    assert!(
        !restored(true).iter().any(|e| matches!(e, Effect::Replaced)),
        "and not again once the fact is kept"
    );
}
