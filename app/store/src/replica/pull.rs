//! One store's pull on a device, as a machine with no IO: the host reports each event and
//! performs each effect, in the order given, one at a time. The machine reads and moves the
//! replica it drives ([`Pulled`]) and keeps no clock; every wait is a length.
//!
//! What it holds to: the heads a pull reaches are those of a whole pull, whatever the division
//! into pieces and whatever comes between them; a piece answered from a frontier the replica no
//! longer stands at is passed over and asked again from where it stands; an answer whose objects
//! do not read is held, said, and asked again only once the box's heads move or the store is
//! reset; an answer that does not parse at all is a cut, asked again after a wait; a start-over
//! in any phase discards what that phase would land; and the machine itself reads no frame of
//! another tab and compacts nothing while a pull runs, owing both to the pull's end.

use std::collections::BTreeSet;

use prodrome_data::event::Hash;

use crate::replica::pulled::{Ask, MOST_TIPS, Piece, Pulled, Since};
use crate::replica::pulling::Lands;
use crate::wire::store::SinceRead;

/// How long a store stays unmoved before its log is compacted: a burst of moves compacts once.
pub const QUIET_MS: u64 = 30_000;
/// A pull that did not end whole is asked again after a wait that doubles from the first to the
/// most.
pub const AGAIN_FIRST_MS: u64 = 2_000;
pub const AGAIN_MOST_MS: u64 = 60_000;

/// What differs between stores, as data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shape {
    pub lands: Lands,
    pub settles: Settles,
}

/// Whether the store's own work runs around its landings (the lines' purge of erased keys before
/// each, and their clean-up and reads of what landed after a pull's last), each in the pull's turn
/// and answered by [`Event::Settled`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Settles {
    Never,
    Around,
}

/// Which of the store's own work a [`Effect::Settle`] runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Work {
    BeforeLanding,
    AfterLast,
}

/// How the store's own work ended: a failure cuts the pull, which is asked again after a wait.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Worked {
    Done,
    Failed(String),
}

/// Which arming of a timer a [`Event::Due`] answers. A host cannot recall a timer that fired
/// before it was cleared, so a `Due` of an arming since cleared or replaced moves nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Arming(pub u64);

/// The arming each timer stands armed with, and the next to give.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Armed {
    again: Option<Arming>,
    quiet: Option<Arming>,
    next: u64,
}

impl Armed {
    fn of(&mut self, t: Timer) -> &mut Option<Arming> {
        match t {
            Timer::Again => &mut self.again,
            Timer::Quiet => &mut self.quiet,
        }
    }
}

/// One store's pull.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pull {
    shape: Shape,
    phase: Phase,
    /// The wait before the next pull after one that was cut.
    again: u64,
    open: Open,
    whole: Whole,
    compaction: Compaction,
    catch_up: CatchUp,
    keep: Told,
    refusal: Told,
    reset: Resetting,
    work: Told,
    armed: Armed,
    /// The newest heads the box named while a pull ran: a refusal at other heads asks again.
    heard: Option<BTreeSet<Hash>>,
    /// The replica's generation as this machine last knew it.
    generation: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Phase {
    /// The device's log is not read yet.
    Restoring(Wanted),
    /// No reading wants the store, so nothing pulls it.
    Unwanted,
    /// What other tabs kept is read before the pull asks.
    CatchingUp(Then),
    Asking {
        asked: Stood,
        /// What the box was sent: `asked.since`, or the replica's tips after the box let it go.
        named: Ask,
        start: Start,
        then: Then,
    },
    /// A piece kept, the store's own work running before it lands; or the last landed, the work
    /// after it running.
    Settling {
        asked: Stood,
        start: Start,
        then: Then,
        landing: Landing,
    },
    /// The last pull ended whole.
    Rested,
    /// The last pull was cut; the next waits for [`Timer::Again`].
    Waiting,
    /// The box's last answer did not read; asked again once its heads differ from these.
    Refused { heads: BTreeSet<Hash> },
}

/// What a settling pull does once settled: land, end whole (the work after its last landing
/// ran), or ask again, since the store started over under it and what it would land is gone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Landing {
    Due(Last),
    Landed,
    Discarded,
}

/// Where the replica stood when it asked: a piece that moves neither moved nothing, and asking
/// again would ask the same.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Stood {
    since: Since,
    heads: BTreeSet<Hash>,
}

impl Stood {
    fn of<R: Pulled + ?Sized>(replica: &R) -> Self {
        Stood {
            since: replica.since(),
            heads: replica.heads(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Wanted {
    No,
    Yes,
}

/// What follows the pull that runs: nothing, or one more pull, since something asked during it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Then {
    Rest,
    Again,
}

/// Whether the pull began from nothing held: only such a pull can find the box's own copy open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Start {
    FromNothing,
    FromHeld,
}

/// Whether the box's own copy was found not closed under its parents: then it is held as it
/// is, said once, and never started over for that again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Open {
    Unsaid,
    Said,
}

/// Whether a pull has ended whole since the store last started over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Whole {
    Never,
    Since,
}

/// Whether the owner's reset is writing the log over, and how many times it has tried.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Resetting {
    Idle,
    Running { tries: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Compaction {
    Idle,
    /// Asked while a pull ran.
    Owed,
    Running {
        tries: u8,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CatchUp {
    Idle,
    /// Asked while a pull ran.
    Owed,
}

/// Whether a row of what the copy leaves out stands said, so it is cleared once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Told {
    Clear,
    Said,
}

/// Which landing: one of several pieces (the lines land each), or the pull's last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Last {
    More,
    Whole,
}

/// Whether a read of the device's log took anything into the replica.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Took {
    Nothing,
    Frames,
}

/// How an append of a frame to the device's log ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Appended {
    Kept,
    /// The log began again under this tab (a reset in another, or the device cleared): it is
    /// read whole.
    BeganAgain,
    NotKept(String),
}

/// How the owner's reset's write of the log ended: done, behind another tab's writes, which are
/// read first, or failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Logged {
    Done,
    Behind,
    Failed(String),
}

/// How a compaction ended: done, failed, or behind another tab's writes, which are read first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Folded {
    Done,
    Behind,
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Timer {
    Again,
    Quiet,
}

/// What the host reports.
#[derive(Debug, Clone)]
pub enum Event<A> {
    /// The box's copy was found open; heard before `Restored`.
    WasOpen,
    /// The device's log read whole at load.
    Restored(Took),
    /// What other tabs kept since this one last read, read.
    CaughtUp(Took),
    /// A reading wants the store.
    Want,
    /// The box's heads, from its stream.
    Heard(BTreeSet<Hash>),
    /// Another tab appended to the log.
    Wake,
    /// The answer to the [`Effect::Ask`] from `asked`, heard at `at`. An answer is a function of
    /// its question, so one to any but the last ask moves nothing.
    Answered {
        asked: Ask,
        piece: Piece<A>,
        at: u64,
    },
    /// The [`Effect::Ask`] from `asked` got no answer.
    Failed {
        asked: Ask,
    },
    /// The [`Effect::Ask`] from `asked` got an answer the host could not read at all.
    Unread {
        asked: Ask,
        why: String,
    },
    /// How the store's own work of the last [`Effect::Settle`] ended.
    Settled(Worked),
    /// A frame appended: one of a [`Effect::Keep`] or [`Effect::Piece`] where it was not simply kept, or one of this
    /// tab's own writes, which the host keeps without the machine.
    Appended(Appended),
    /// The timer of this arming fired; the host may report one it cleared after it fired.
    Due(Timer, Arming),
    /// The page is hidden, and may be closed: the log is compacted now.
    Hidden,
    /// The store's own work asks for a compaction.
    Compact,
    Compacted(Folded),
    /// The owner's reset: the store starts over from nothing and is pulled again.
    Reset,
    /// How the [`Effect::ResetLog`] ended.
    ResetLogged(Logged),
}

/// What the host performs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect<S> {
    /// Read what other tabs kept and report [`Event::CaughtUp`].
    CatchUp,
    /// Ask the box from `since` and report [`Event::Answered`] or [`Event::Failed`].
    Ask(Ask),
    /// Append the move's frame to the log and say what it moved; report [`Event::Appended`]
    /// where the log did not keep it, or began again.
    Keep(S),
    /// The same for a piece, which moves no reading until it lands: nothing is said.
    Piece(S),
    /// Say what the move moved, keeping no frame of it.
    Moved(S),
    /// Write the log over with the replica's snapshot and report [`Event::ResetLogged`].
    ResetLog,
    /// The box answered what this build cannot read: say that a newer build may serve it.
    Unread(String),
    Say(Said),
    Bar(Bar),
    /// A pull begins: what waited for the next pull waits for this one.
    Began,
    /// Run the store's own work, in the pull's turn, and report [`Event::Settled`].
    Settle(Work),
    Landed(Last),
    /// The store started over: a wait on a landing waits on the next.
    Replaced,
    Ended(Ended),
    /// Compact the log and report [`Event::Compacted`].
    Compact,
    /// Arm `Timer` to report [`Event::Due`] of this arming after this many milliseconds,
    /// replacing any armed.
    Wait(Timer, u64, Arming),
    Clear(Timer),
}

/// Which event says an effect failed on the host, for an effect the machine waits on one of: an
/// effect a host could not perform, or could not even read, is answered so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    CatchUp,
    Ask(Ask),
    Keep,
    ResetLog,
    Settle,
    Compact,
}

impl Failure {
    /// The event, `why` the host's words.
    #[must_use]
    pub fn event<A>(self, why: String) -> Event<A> {
        match self {
            Failure::CatchUp => Event::CaughtUp(Took::Nothing),
            Failure::Ask(asked) => Event::Failed { asked },
            Failure::Keep => Event::Appended(Appended::NotKept(why)),
            Failure::ResetLog => Event::ResetLogged(Logged::Failed(why)),
            Failure::Settle => Event::Settled(Worked::Failed(why)),
            Failure::Compact => Event::Compacted(Folded::Failed),
        }
    }
}

impl<S> Effect<S> {
    #[must_use]
    pub fn failure(&self) -> Option<Failure> {
        match self {
            Effect::CatchUp => Some(Failure::CatchUp),
            Effect::Ask(since) => Some(Failure::Ask(since.clone())),
            Effect::Keep(_) | Effect::Piece(_) => Some(Failure::Keep),
            Effect::ResetLog => Some(Failure::ResetLog),
            Effect::Settle(_) => Some(Failure::Settle),
            Effect::Compact => Some(Failure::Compact),
            Effect::Moved(_)
            | Effect::Unread(_)
            | Effect::Say(_)
            | Effect::Bar(_)
            | Effect::Began
            | Effect::Landed(_)
            | Effect::Replaced
            | Effect::Ended(_)
            | Effect::Wait(..)
            | Effect::Clear(_) => None,
        }
    }
}

/// A row of what the device's copy leaves out, set or cleared.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Said {
    /// Whether the box answered with an earlier epoch than the word held.
    Epoch(Epoch),
    /// A move the device did not keep; `None` once one is kept again.
    Keep(Option<String>),
    /// The box's own copy is not closed under its parents.
    Open,
    /// The box's answer does not read; `None` once a pull ends whole.
    Refused(Option<String>),
    /// The owner's reset was not kept on the device, and why; `None` once it was.
    Reset(Option<String>),
    /// The store's own work failed, and why; `None` once a pull ends whole.
    Work(Option<String>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Epoch {
    On,
    WentBack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bar {
    Piece { size: u64, weight: u64 },
    Pulled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended {
    /// `First`: the first whole pull since the store last started over.
    Whole(FirstWhole),
    Cut,
    Refused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FirstWhole {
    First,
    Again,
}

/// An event that cannot follow the state: the state is unchanged, and the host says so.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("a pull heard {event} while {phase}")]
pub struct Unexpected {
    pub phase: &'static str,
    pub event: &'static str,
}

impl Pull {
    #[must_use]
    pub fn new(shape: Shape) -> Self {
        Pull {
            shape,
            phase: Phase::Restoring(Wanted::No),
            again: AGAIN_FIRST_MS,
            open: Open::Unsaid,
            whole: Whole::Never,
            compaction: Compaction::Idle,
            catch_up: CatchUp::Idle,
            keep: Told::Clear,
            refusal: Told::Clear,
            reset: Resetting::Idle,
            work: Told::Clear,
            armed: Armed {
                again: None,
                quiet: None,
                next: 0,
            },
            heard: None,
            generation: 0,
        }
    }

    /// Whether a pull has ended whole since the store last started over: until then the store
    /// may not hold all the box does.
    #[must_use]
    pub fn ever_whole(&self) -> bool {
        self.whole == Whole::Since
    }

    /// Whether a reading has asked for the store.
    #[must_use]
    pub fn wanted(&self) -> bool {
        match self.phase {
            Phase::Restoring(w) => w == Wanted::Yes,
            Phase::Unwanted => false,
            Phase::CatchingUp(_)
            | Phase::Asking { .. }
            | Phase::Settling { .. }
            | Phase::Rested
            | Phase::Waiting
            | Phase::Refused { .. } => true,
        }
    }

    /// The machine's answer to `event`.
    ///
    /// # Errors
    /// [`Unexpected`] where the event cannot follow the state; nothing moved.
    pub fn step<R: Pulled + ?Sized>(
        &mut self,
        replica: &mut R,
        event: Event<R::Answer>,
    ) -> Result<Vec<Effect<R::Step>>, Unexpected> {
        let mut out = Vec::new();
        match event {
            Event::WasOpen => {
                if !matches!(self.phase, Phase::Restoring(_)) {
                    return Err(self.unexpected("WasOpen"));
                }
                self.open = Open::Said;
            }
            Event::Restored(took) => {
                let Phase::Restoring(wanted) = self.phase else {
                    return Err(self.unexpected("Restored"));
                };
                self.generation = replica.generation();
                self.read(replica, took, &mut out);
                match wanted {
                    Wanted::Yes => self.begin(&mut out),
                    Wanted::No => self.phase = Phase::Unwanted,
                }
            }
            Event::CaughtUp(took) => {
                self.read(replica, took, &mut out);
                if let Phase::CatchingUp(then) = self.phase {
                    let asked = Stood::of(replica);
                    let start = match asked.since {
                        Since::Nothing => Start::FromNothing,
                        Since::Named(_) => Start::FromHeld,
                    };
                    self.ask(asked, start, then, &mut out);
                }
            }
            Event::Want => self.want(&mut out),
            Event::Heard(heads) => self.heard(replica, &heads, &mut out),
            Event::Wake => self.catch_up(&mut out),
            Event::Answered {
                asked: by,
                piece,
                at,
            } => match self.phase.clone() {
                Phase::Asking {
                    asked,
                    named,
                    start,
                    then,
                } if named == by => {
                    self.answered(replica, piece, at, (asked, named, start, then), &mut out);
                }
                _ => return Err(self.unexpected("Answered")),
            },
            Event::Failed { asked: by } => match self.phase {
                Phase::Asking {
                    ref named, then, ..
                } if *named == by => self.cut(then, &mut out),
                _ => return Err(self.unexpected("Failed")),
            },
            Event::Unread { asked: by, why } => match self.phase {
                Phase::Asking {
                    ref named, then, ..
                } if *named == by => {
                    out.push(Effect::Unread(why));
                    self.cut(then, &mut out);
                }
                _ => return Err(self.unexpected("Unread")),
            },
            Event::Settled(worked) => self.settled(replica, worked, &mut out)?,
            Event::Appended(appended) => self.appended(appended, &mut out),
            Event::Due(timer, arming) => self.due(timer, arming, &mut out)?,
            Event::Hidden | Event::Compact => self.compact(&mut out),
            Event::Compacted(folded) => self.compacted(folded, &mut out)?,
            Event::Reset => self.reset(replica, &mut out)?,
            Event::ResetLogged(logged) => self.reset_logged(logged, &mut out)?,
        }
        Ok(out)
    }

    fn settled<R: Pulled + ?Sized>(
        &mut self,
        replica: &mut R,
        worked: Worked,
        out: &mut Vec<Effect<R::Step>>,
    ) -> Result<(), Unexpected> {
        let Phase::Settling {
            asked,
            start,
            then,
            landing,
        } = self.phase.clone()
        else {
            return Err(self.unexpected("Settled"));
        };
        match (worked, landing) {
            (Worked::Failed(why), _) => {
                self.work = Told::Said;
                out.push(Effect::Say(Said::Work(Some(why))));
                self.cut(then, out);
            }
            (Worked::Done, Landing::Due(last)) => {
                self.landed(replica, (asked, start, then), last, out);
            }
            (Worked::Done, Landing::Landed) => self.ended_whole(replica, start, then, out),
            (Worked::Done, Landing::Discarded) => self.ask(Stood::of(replica), start, then, out),
        }
        Ok(())
    }

    /// A timer fired: one of an arming since cleared or replaced moves nothing.
    fn due<S>(
        &mut self,
        timer: Timer,
        arming: Arming,
        out: &mut Vec<Effect<S>>,
    ) -> Result<(), Unexpected> {
        if arming.0 >= self.armed.next {
            return Err(self.unexpected("Due of no arming"));
        }
        if *self.armed.of(timer) != Some(arming) {
            return Ok(());
        }
        match timer {
            Timer::Again => {
                // Armed only by a cut, and cleared by every way out of the wait it begins.
                if self.phase != Phase::Waiting {
                    return Err(self.unexpected("Due(Again)"));
                }
                self.armed.again = None;
                self.begin(out);
            }
            Timer::Quiet => {
                self.armed.quiet = None;
                self.compact(out);
            }
        }
        Ok(())
    }

    fn wait<S>(&mut self, timer: Timer, ms: u64) -> Effect<S> {
        let arming = Arming(self.armed.next);
        self.armed.next += 1;
        *self.armed.of(timer) = Some(arming);
        Effect::Wait(timer, ms, arming)
    }

    fn clear<S>(&mut self, timer: Timer) -> Effect<S> {
        *self.armed.of(timer) = None;
        Effect::Clear(timer)
    }

    fn compacted<S>(&mut self, folded: Folded, out: &mut Vec<Effect<S>>) -> Result<(), Unexpected> {
        let Compaction::Running { tries } = self.compaction else {
            return Err(self.unexpected("Compacted"));
        };
        self.compaction = Compaction::Idle;
        if folded == Folded::Behind && tries < 2 {
            self.compaction = Compaction::Running { tries: tries + 1 };
            out.extend([Effect::CatchUp, Effect::Compact]);
        }
        Ok(())
    }

    fn reset<R: Pulled + ?Sized>(
        &mut self,
        replica: &mut R,
        out: &mut Vec<Effect<R::Step>>,
    ) -> Result<(), Unexpected> {
        if matches!(self.phase, Phase::Restoring(_))
            || matches!(self.reset, Resetting::Running { .. })
        {
            return Err(self.unexpected("Reset"));
        }
        let step = replica.start_over();
        self.generation = replica.generation();
        self.started_over();
        self.reset = Resetting::Running { tries: 1 };
        out.extend([Effect::Moved(step), Effect::Replaced, Effect::ResetLog]);
        match self.phase {
            Phase::CatchingUp(_) | Phase::Asking { .. } | Phase::Settling { .. } => {
                self.then_again();
            }
            Phase::Restoring(_)
            | Phase::Unwanted
            | Phase::Rested
            | Phase::Waiting
            | Phase::Refused { .. } => self.begin(out),
        }
        Ok(())
    }

    fn reset_logged<S>(
        &mut self,
        logged: Logged,
        out: &mut Vec<Effect<S>>,
    ) -> Result<(), Unexpected> {
        let Resetting::Running { tries } = self.reset else {
            return Err(self.unexpected("ResetLogged"));
        };
        self.reset = Resetting::Idle;
        match logged {
            Logged::Done => out.push(Effect::Say(Said::Reset(None))),
            Logged::Behind if tries < 2 => {
                self.reset = Resetting::Running { tries: tries + 1 };
                out.extend([Effect::CatchUp, Effect::ResetLog]);
            }
            Logged::Behind => out.push(Effect::Say(Said::Reset(Some(
                "another tab kept writing to it meanwhile".to_owned(),
            )))),
            Logged::Failed(why) => out.push(Effect::Say(Said::Reset(Some(why)))),
        }
        Ok(())
    }

    fn unexpected(&self, event: &'static str) -> Unexpected {
        let phase = match self.phase {
            Phase::Restoring(_) => "restoring",
            Phase::Unwanted => "unwanted",
            Phase::CatchingUp(_) => "catching up",
            Phase::Asking { .. } => "asking",
            Phase::Settling { .. } => "settling",
            Phase::Rested => "rested",
            Phase::Waiting => "waiting",
            Phase::Refused { .. } => "refused",
        };
        Unexpected { phase, event }
    }

    /// A read of the log that took frames may have taken another tab's start-over, which is this
    /// store's too; or frames whose earlier frames another tab's clearing took: rows that do not
    /// hold all a pull can leave start over.
    fn read<R: Pulled + ?Sized>(
        &mut self,
        replica: &mut R,
        took: Took,
        out: &mut Vec<Effect<R::Step>>,
    ) {
        if replica.generation() > self.generation {
            self.generation = replica.generation();
            self.started_over();
            out.push(Effect::Replaced);
        }
        if took == Took::Frames && self.open == Open::Unsaid && !replica.closed() {
            self.start_over(replica, out);
        }
    }

    fn start_over<R: Pulled + ?Sized>(&mut self, replica: &mut R, out: &mut Vec<Effect<R::Step>>) {
        let step = replica.start_over();
        self.generation = replica.generation();
        self.started_over();
        self.keep(Effect::Keep(step), out);
        out.push(Effect::Replaced);
    }

    /// What each phase would land is gone: an ask in flight is now from nothing (its answer is
    /// passed over, since the frontier moved), and a piece waiting to land lands nothing.
    fn started_over(&mut self) {
        self.whole = Whole::Never;
        match &mut self.phase {
            Phase::Asking { start, .. } => *start = Start::FromNothing,
            Phase::Settling { start, landing, .. } => {
                *start = Start::FromNothing;
                *landing = Landing::Discarded;
            }
            Phase::Restoring(_)
            | Phase::Unwanted
            | Phase::CatchingUp(_)
            | Phase::Rested
            | Phase::Waiting
            | Phase::Refused { .. } => {}
        }
    }

    fn want<S>(&mut self, out: &mut Vec<Effect<S>>) {
        match self.phase {
            Phase::Restoring(_) => self.phase = Phase::Restoring(Wanted::Yes),
            Phase::Unwanted | Phase::Rested | Phase::Waiting => self.begin(out),
            Phase::CatchingUp(_) | Phase::Asking { .. } | Phase::Settling { .. } => {
                self.then_again();
            }
            // The box would answer the same: what waits on this pull is answered at once.
            Phase::Refused { .. } => out.extend([Effect::Began, Effect::Ended(Ended::Refused)]),
        }
    }

    fn heard<R: Pulled + ?Sized>(
        &mut self,
        replica: &R,
        heads: &BTreeSet<Hash>,
        out: &mut Vec<Effect<R::Step>>,
    ) {
        match &self.phase {
            Phase::Restoring(_) | Phase::Unwanted => {}
            Phase::CatchingUp(_) | Phase::Asking { .. } | Phase::Settling { .. } => {
                self.heard = Some(heads.clone());
                if replica.behind(heads) {
                    self.then_again();
                }
            }
            Phase::Rested | Phase::Waiting => {
                if replica.behind(heads) {
                    self.begin(out);
                }
            }
            Phase::Refused { heads: at } => {
                if at != heads && replica.behind(heads) {
                    self.begin(out);
                }
            }
        }
    }

    fn then_again(&mut self) {
        match &mut self.phase {
            Phase::CatchingUp(then) | Phase::Asking { then, .. } | Phase::Settling { then, .. } => {
                *then = Then::Again;
            }
            Phase::Restoring(_)
            | Phase::Unwanted
            | Phase::Rested
            | Phase::Waiting
            | Phase::Refused { .. } => {}
        }
    }

    fn begin<S>(&mut self, out: &mut Vec<Effect<S>>) {
        self.phase = Phase::CatchingUp(Then::Rest);
        let clear = self.clear(Timer::Again);
        out.extend([clear, Effect::Began, Effect::CatchUp]);
    }

    fn ask<S>(&mut self, asked: Stood, start: Start, then: Then, out: &mut Vec<Effect<S>>) {
        let named = Ask::From(asked.since.clone());
        self.ask_named(asked, named, start, then, out);
    }

    fn ask_named<S>(
        &mut self,
        asked: Stood,
        named: Ask,
        start: Start,
        then: Then,
        out: &mut Vec<Effect<S>>,
    ) {
        out.push(Effect::Ask(named.clone()));
        self.phase = Phase::Asking {
            asked,
            named,
            start,
            then,
        };
    }

    fn answered<R: Pulled + ?Sized>(
        &mut self,
        replica: &mut R,
        piece: Piece<R::Answer>,
        at: u64,
        (asked, named, start, then): (Stood, Ask, Start, Then),
        out: &mut Vec<Effect<R::Step>>,
    ) {
        // A reset or another tab's frames came between: the piece is passed over.
        if replica.since() != asked.since {
            return self.ask(Stood::of(replica), start, then, out);
        }
        // The box let the digest go and sent nothing: ask once with the tips. A pull by tips is
        // never answered as unknown, so this asks no twice.
        match (&named, piece.since) {
            (Ask::From(Since::Named(_)), SinceRead::Unknown) => {
                let tips = replica.heads().into_iter().take(MOST_TIPS).collect();
                return self.ask_named(asked, Ask::Tips(tips), start, then, out);
            }
            (Ask::From(Since::Named(_)), SinceRead::Known)
            | (Ask::From(Since::Nothing) | Ask::Tips(_), SinceRead::Known | SinceRead::Unknown) => {
            }
        }
        if replica.overtaken(piece.epoch) {
            self.start_over(replica, out);
            return self.ask(Stood::of(replica), Start::FromNothing, then, out);
        }
        let epoch = if replica.went_back(piece.epoch) {
            Epoch::WentBack
        } else {
            Epoch::On
        };
        out.extend([
            Effect::Say(Said::Epoch(epoch)),
            Effect::Bar(Bar::Piece {
                size: piece.size,
                weight: piece.weight,
            }),
        ]);
        let Piece {
            answer,
            rest,
            heads,
            ..
        } = piece;
        match replica.piece(answer, at) {
            Err(why) => {
                self.refusal = Told::Said;
                // The box named other heads while this pull ran: what it holds now may read.
                let moved = self
                    .heard
                    .take()
                    .is_some_and(|h| h != heads && replica.behind(&h));
                self.phase = Phase::Refused { heads };
                out.extend([
                    Effect::Say(Said::Refused(Some(why.to_string()))),
                    Effect::Bar(Bar::Pulled),
                    Effect::Ended(Ended::Refused),
                ]);
                self.pull_ended(out);
                if moved {
                    self.begin(out);
                } else if then == Then::Again {
                    // A pull asked for during this one would be answered the same: it ends at once.
                    out.extend([Effect::Began, Effect::Ended(Ended::Refused)]);
                }
            }
            Ok(step) => {
                self.keep(Effect::Piece(step), out);
                match (rest, self.shape.lands) {
                    (0, _) => self.land(replica, (asked, start, then), Last::Whole, out),
                    (_, Lands::ByPiece) => {
                        self.land(replica, (asked, start, then), Last::More, out);
                    }
                    (_, Lands::Whole) => self.next(replica, (asked, start, then), out),
                }
            }
        }
    }

    fn land<R: Pulled + ?Sized>(
        &mut self,
        replica: &mut R,
        (asked, start, then): (Stood, Start, Then),
        last: Last,
        out: &mut Vec<Effect<R::Step>>,
    ) {
        match self.shape.settles {
            Settles::Never => self.landed(replica, (asked, start, then), last, out),
            Settles::Around => {
                self.phase = Phase::Settling {
                    asked,
                    start,
                    then,
                    landing: Landing::Due(last),
                };
                out.push(Effect::Settle(Work::BeforeLanding));
            }
        }
    }

    fn landed<R: Pulled + ?Sized>(
        &mut self,
        replica: &mut R,
        (asked, start, then): (Stood, Start, Then),
        last: Last,
        out: &mut Vec<Effect<R::Step>>,
    ) {
        self.keep(Effect::Keep(replica.land()), out);
        out.push(Effect::Landed(last));
        match (last, self.shape.settles) {
            (Last::More, _) => self.next(replica, (asked, start, then), out),
            (Last::Whole, Settles::Never) => self.ended_whole(replica, start, then, out),
            (Last::Whole, Settles::Around) => {
                self.phase = Phase::Settling {
                    asked,
                    start,
                    then,
                    landing: Landing::Landed,
                };
                out.push(Effect::Settle(Work::AfterLast));
            }
        }
    }

    /// The next piece, asked from where the replica stands, or a cut where the piece moved
    /// nothing, since asking again would ask the same.
    fn next<R: Pulled + ?Sized>(
        &mut self,
        replica: &R,
        (asked, start, then): (Stood, Start, Then),
        out: &mut Vec<Effect<R::Step>>,
    ) {
        let now = Stood::of(replica);
        if now == asked {
            self.cut(then, out);
        } else {
            self.ask(now, start, then, out);
        }
    }

    fn ended_whole<R: Pulled + ?Sized>(
        &mut self,
        replica: &R,
        start: Start,
        then: Then,
        out: &mut Vec<Effect<R::Step>>,
    ) {
        out.push(Effect::Bar(Bar::Pulled));
        if start == Start::FromNothing && self.open == Open::Unsaid && !replica.closed() {
            self.open = Open::Said;
            out.push(Effect::Say(Said::Open));
        }
        if self.refusal == Told::Said {
            self.refusal = Told::Clear;
            out.push(Effect::Say(Said::Refused(None)));
        }
        if self.work == Told::Said {
            self.work = Told::Clear;
            out.push(Effect::Say(Said::Work(None)));
        }
        let first = match self.whole {
            Whole::Never => FirstWhole::First,
            Whole::Since => FirstWhole::Again,
        };
        self.whole = Whole::Since;
        self.again = AGAIN_FIRST_MS;
        let clear = self.clear(Timer::Again);
        out.extend([clear, Effect::Ended(Ended::Whole(first))]);
        self.phase = Phase::Rested;
        self.pull_ended(out);
        match then {
            Then::Rest => self.phase = Phase::Rested,
            Then::Again => self.begin(out),
        }
    }

    fn cut<S>(&mut self, then: Then, out: &mut Vec<Effect<S>>) {
        out.extend([Effect::Bar(Bar::Pulled), Effect::Ended(Ended::Cut)]);
        let wait = self.again;
        self.again = (self.again * 2).min(AGAIN_MOST_MS);
        self.phase = Phase::Waiting;
        self.pull_ended(out);
        match then {
            Then::Rest => {
                self.phase = Phase::Waiting;
                let armed = self.wait(Timer::Again, wait);
                out.push(armed);
            }
            Then::Again => self.begin(out),
        }
    }

    /// What a pull owed goes now that it ended: the frames other tabs kept, then a compaction.
    fn pull_ended<S>(&mut self, out: &mut Vec<Effect<S>>) {
        self.heard = None;
        if self.catch_up == CatchUp::Owed {
            self.catch_up = CatchUp::Idle;
            out.push(Effect::CatchUp);
        }
        if self.compaction == Compaction::Owed {
            self.compaction = Compaction::Idle;
            self.compact(out);
        }
    }

    /// Another tab's frames read while a pull runs would move the frontier under its answers, so
    /// every piece would be asked twice: they are read when the pull ends.
    fn catch_up<S>(&mut self, out: &mut Vec<Effect<S>>) {
        match self.phase {
            Phase::Asking { .. } | Phase::Settling { .. } => self.catch_up = CatchUp::Owed,
            Phase::Restoring(_)
            | Phase::Unwanted
            | Phase::CatchingUp(_)
            | Phase::Rested
            | Phase::Waiting
            | Phase::Refused { .. } => out.push(Effect::CatchUp),
        }
    }

    /// A compaction reads what other tabs kept first, so it waits for the pull to end.
    fn compact<S>(&mut self, out: &mut Vec<Effect<S>>) {
        let clear = self.clear(Timer::Quiet);
        out.push(clear);
        match (self.compaction, &self.phase) {
            (Compaction::Running { .. } | Compaction::Owed, _) => {}
            (Compaction::Idle, Phase::Asking { .. } | Phase::Settling { .. }) => {
                self.compaction = Compaction::Owed;
            }
            (
                Compaction::Idle,
                Phase::Restoring(_)
                | Phase::Unwanted
                | Phase::CatchingUp(_)
                | Phase::Rested
                | Phase::Waiting
                | Phase::Refused { .. },
            ) => {
                self.compaction = Compaction::Running { tries: 1 };
                out.extend([Effect::CatchUp, Effect::Compact]);
            }
        }
    }

    /// A move to keep, `Keep` or `Piece`. The host reports [`Event::Appended`] for it only where
    /// it was not kept as asked, so a row that said a move was not kept is cleared before the next
    /// is tried.
    fn keep<S>(&mut self, keep: Effect<S>, out: &mut Vec<Effect<S>>) {
        if self.keep == Told::Said {
            self.keep = Told::Clear;
            out.push(Effect::Say(Said::Keep(None)));
        }
        let quiet = self.wait(Timer::Quiet, QUIET_MS);
        out.extend([keep, quiet]);
    }

    fn appended<S>(&mut self, appended: Appended, out: &mut Vec<Effect<S>>) {
        match appended {
            Appended::Kept | Appended::BeganAgain => {
                if self.keep == Told::Said {
                    self.keep = Told::Clear;
                    out.push(Effect::Say(Said::Keep(None)));
                }
                let quiet = self.wait(Timer::Quiet, QUIET_MS);
                out.push(quiet);
                if appended == Appended::BeganAgain {
                    self.catch_up(out);
                }
            }
            Appended::NotKept(why) => {
                self.keep = Told::Said;
                out.push(Effect::Say(Said::Keep(Some(why))));
            }
        }
    }
}
