//! The pull machine of `suzatary_store::replica::pull` at the tab's stores: an event in as its
//! kind and one argument beside the box's answer as text, the effects out as JSON beside the
//! frames they keep.
//!
//! The events, `kind` then `arg`: `WasOpen`; `Restored` and `CaughtUp` with `Nothing` or `Frames`; `Want`;
//! `Heard` with the heads as a JSON array; `Wake`; `Answered` with the `since` asked (`""` for
//! nothing), the answer in `text`, heard at `at` (an answer this build cannot read is the event
//! `Unread`, never a throw); `Failed` with the `since` asked; `Settled` with `Done` or `Failed`
//! (why in `text`); `Appended` with `Kept`, `BeganAgain` or `NotKept` (why in `text`); `Due` with
//! `Again` or `Quiet`, the arming in `text`; `Hidden`; `Compact`; `Compacted` with `Done`,
//! `Behind` or `Failed`; `Reset`; `ResetLogged` with `Done`, `Behind` or `Failed` (why in `text`).
//!
//! Each effect is printed beside the event that says it failed (`failed`), so a host that cannot
//! perform it, or cannot even read it, reports that event with its why in `text`. A frame that
//! does not print is a keep that failed: the machine hears it in the same call, and no step
//! throws once the machine has moved.

use std::collections::BTreeSet;

use prodrome_data::event::Hash;
use serde::Serialize;
use suzatary_store::replica::pull::{
    Appended, Arming, Bar, Effect, Ended, Epoch, Event, Failure, FirstWhole, Folded, Last, Logged,
    Pull, Said, Shape, Timer, Took, Work, Worked,
};
use suzatary_store::replica::pulled::{Ask, Piece, Pulled, Since, TIPS_PREFIX};
use wasm_bindgen::prelude::*;

use crate::line_rows::whole;
use crate::{json, parsed, refused};

/// A move of a replica a pull drives: what it moved for a reader, and its frame, or why the frame
/// did not print.
pub struct Stepped {
    pub(crate) frame: Result<Vec<u8>, String>,
    pub(crate) moved: String,
}

/// A store's pull and the frames its last step kept, each read once by index (`frame`).
pub(crate) struct Puller {
    pull: Pull,
    frames: Vec<Vec<u8>>,
}

impl Puller {
    pub(crate) fn new(shape: Shape) -> Self {
        Puller {
            pull: Pull::new(shape),
            frames: Vec::new(),
        }
    }

    pub(crate) fn pull(&self) -> &Pull {
        &self.pull
    }

    /// The frame the last step's effect names by `index`.
    pub(crate) fn frame(&self, index: usize) -> Result<Vec<u8>, JsError> {
        self.frames
            .get(index)
            .cloned()
            .ok_or_else(|| refused(format!("the last step named no frame {index}")))
    }
}

/// A step's effects as the host reads them.
#[derive(Serialize)]
#[serde(tag = "type")]
enum Printed {
    CatchUp,
    Ask {
        since: String,
    },
    /// `delta` names the frame by index; `moved` is what the move moved, as a move's `moved` is.
    Keep {
        delta: usize,
        moved: String,
    },
    Piece {
        delta: usize,
    },
    Moved {
        moved: String,
    },
    ResetLog,
    Unread {
        why: String,
    },
    Say {
        said: Saying,
    },
    Bar {
        bar: Barred,
    },
    Began,
    Settle {
        work: &'static str,
    },
    Landed {
        last: bool,
    },
    Replaced,
    Ended {
        ended: &'static str,
        first: bool,
    },
    Compact,
    Wait {
        timer: &'static str,
        ms: u64,
        arming: u64,
    },
    Clear {
        timer: &'static str,
    },
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum Saying {
    Epoch {
        #[serde(rename = "wentBack")]
        went_back: bool,
    },
    Keep {
        why: Option<String>,
    },
    Open,
    Refused {
        why: Option<String>,
    },
    Reset {
        why: Option<String>,
    },
    Work {
        why: Option<String>,
    },
}

/// An effect as printed, beside the event (`kind` and `arg`) that says it failed, if the machine
/// waits on one.
#[derive(Serialize)]
struct Out {
    f: Printed,
    failed: Option<Failing>,
}

#[derive(Serialize)]
struct Failing {
    kind: &'static str,
    arg: String,
}

#[derive(Serialize)]
#[serde(tag = "type")]
enum Barred {
    Piece { size: u64, weight: u64 },
    Pulled,
}

/// What the host asked, as `ask_text` printed it: `""`, a digest, or `tips:` and names by commas.
fn ask(text: &str) -> Result<Ask, JsError> {
    let hash = |name: &str| Hash::new(name.to_owned()).map_err(|e| refused(format!("asked: {e}")));
    if text.is_empty() {
        return Ok(Ask::From(Since::Nothing));
    }
    match text.strip_prefix(TIPS_PREFIX) {
        Some("") => Ok(Ask::Tips(BTreeSet::new())),
        Some(names) => names
            .split(',')
            .map(hash)
            .collect::<Result<_, _>>()
            .map(Ask::Tips),
        None => hash(text).map(|h| Ask::From(Since::Named(h))),
    }
}

fn unknown(kind: &str, arg: &str) -> JsError {
    refused(format!("no pull event {kind} {arg}"))
}

/// The event `kind` with its one argument `arg`, the answer in `text` read by `answer` where the
/// event is one.
fn event<A>(
    kind: &str,
    arg: &str,
    text: &str,
    at: f64,
    answer: impl FnOnce(&str) -> Result<Piece<A>, String>,
) -> Result<Event<A>, JsError> {
    let took = || match arg {
        "Nothing" => Ok(Took::Nothing),
        "Frames" => Ok(Took::Frames),
        _ => Err(unknown(kind, arg)),
    };
    Ok(match kind {
        "WasOpen" => Event::WasOpen,
        "Restored" => Event::Restored(took()?),
        "CaughtUp" => Event::CaughtUp(took()?),
        "Want" => Event::Want,
        "Heard" => {
            let names: Vec<String> = parsed("heads", arg)?;
            Event::Heard(
                names
                    .into_iter()
                    .map(|n| Hash::new(n).map_err(|e| refused(format!("heads: {e}"))))
                    .collect::<Result<BTreeSet<_>, _>>()?,
            )
        }
        "Wake" => Event::Wake,
        "Answered" => match answer(text) {
            Ok(piece) => Event::Answered {
                asked: ask(arg)?,
                piece,
                at: whole(at, "at")?,
            },
            Err(why) => Event::Unread {
                asked: ask(arg)?,
                why,
            },
        },
        "Failed" => Event::Failed { asked: ask(arg)? },
        "Settled" => Event::Settled(match arg {
            "Done" => Worked::Done,
            "Failed" => Worked::Failed(text.to_owned()),
            _ => return Err(unknown(kind, arg)),
        }),
        "Appended" => Event::Appended(match arg {
            "Kept" => Appended::Kept,
            "BeganAgain" => Appended::BeganAgain,
            "NotKept" => Appended::NotKept(text.to_owned()),
            _ => return Err(unknown(kind, arg)),
        }),
        "Due" => Event::Due(
            match arg {
                "Again" => Timer::Again,
                "Quiet" => Timer::Quiet,
                _ => return Err(unknown(kind, arg)),
            },
            Arming(
                text.parse()
                    .map_err(|e| refused(format!("an arming: {e}")))?,
            ),
        ),
        "Hidden" => Event::Hidden,
        "Compact" => Event::Compact,
        "Compacted" => Event::Compacted(match arg {
            "Done" => Folded::Done,
            "Behind" => Folded::Behind,
            "Failed" => Folded::Failed,
            _ => return Err(unknown(kind, arg)),
        }),
        "Reset" => Event::Reset,
        "ResetLogged" => Event::ResetLogged(match arg {
            "Done" => Logged::Done,
            "Behind" => Logged::Behind,
            "Failed" => Logged::Failed(text.to_owned()),
            _ => return Err(unknown(kind, arg)),
        }),
        _ => return Err(unknown(kind, arg)),
    })
}

/// One step of `puller`'s machine over `replica`: its effects printed. A keep whose frame did not
/// print is heard by the machine as one the device did not keep, its answer printed after.
pub(crate) fn step<R: Pulled<Step = Stepped> + ?Sized>(
    puller: &mut Puller,
    replica: &mut R,
    (kind, arg, text): (&str, &str, &str),
    at: f64,
    answer: impl FnOnce(&str) -> Result<Piece<R::Answer>, String>,
) -> Result<String, JsError> {
    let e = event(kind, arg, text, at, answer)?;
    let mut effects = puller
        .pull
        .step(replica, e)
        .map_err(|u| refused(u.to_string()))?;
    puller.frames.clear();
    let mut printed = Vec::new();
    loop {
        let mut unkept = Vec::new();
        for effect in effects {
            printed.extend(print(effect, &mut puller.frames, &mut unkept));
        }
        let Some(why) = unkept.into_iter().next() else {
            break;
        };
        // The machine said what it moved: only the frame is lost, which a not-kept keep says.
        effects = puller
            .pull
            .step(replica, Event::Appended(Appended::NotKept(why)))
            .map_err(|u| refused(u.to_string()))?;
    }
    json(&printed)
}

fn timer(t: Timer) -> &'static str {
    match t {
        Timer::Again => "Again",
        Timer::Quiet => "Quiet",
    }
}

fn ask_text(a: &Ask) -> String {
    match a {
        Ask::From(Since::Nothing) => String::new(),
        Ask::From(Since::Named(h)) => h.to_hex(),
        Ask::Tips(tips) => format!(
            "{TIPS_PREFIX}{}",
            tips.iter()
                .map(|h| h.to_hex())
                .collect::<Vec<_>>()
                .join(",")
        ),
    }
}

/// The failure event as `event` reads it, its why left to the host.
fn failing(f: Failure) -> Failing {
    let (kind, arg) = match f {
        Failure::CatchUp => ("CaughtUp", "Nothing".to_owned()),
        Failure::Ask(asked) => ("Failed", ask_text(&asked)),
        Failure::Keep => ("Appended", "NotKept".to_owned()),
        Failure::ResetLog => ("ResetLogged", "Failed".to_owned()),
        Failure::Settle => ("Settled", "Failed".to_owned()),
        Failure::Compact => ("Compacted", "Failed".to_owned()),
    };
    Failing { kind, arg }
}

/// `effect` printed, none where it is a keep whose frame did not print and says nothing: why is
/// pushed on `unkept`.
fn print(
    effect: Effect<Stepped>,
    frames: &mut Vec<Vec<u8>>,
    unkept: &mut Vec<String>,
) -> Option<Out> {
    let failed = effect.failure().map(failing);
    let mut frame = |s: Stepped| match s.frame {
        Ok(bytes) => {
            frames.push(bytes);
            Ok((frames.len() - 1, s.moved))
        }
        Err(why) => {
            unkept.push(why);
            Err(s.moved)
        }
    };
    let f = match effect {
        Effect::CatchUp => Printed::CatchUp,
        Effect::Ask(s) => Printed::Ask {
            since: ask_text(&s),
        },
        Effect::Keep(m) => match frame(m) {
            Ok((delta, moved)) => Printed::Keep { delta, moved },
            Err(moved) => Printed::Moved { moved },
        },
        Effect::Piece(m) => match frame(m) {
            Ok((delta, _)) => Printed::Piece { delta },
            Err(_) => return None,
        },
        Effect::Moved(m) => Printed::Moved { moved: m.moved },
        Effect::ResetLog => Printed::ResetLog,
        Effect::Unread(why) => Printed::Unread { why },
        Effect::Say(said) => Printed::Say {
            said: match said {
                Said::Epoch(e) => Saying::Epoch {
                    went_back: e == Epoch::WentBack,
                },
                Said::Keep(why) => Saying::Keep { why },
                Said::Open => Saying::Open,
                Said::Refused(why) => Saying::Refused { why },
                Said::Reset(why) => Saying::Reset { why },
                Said::Work(why) => Saying::Work { why },
            },
        },
        Effect::Bar(Bar::Piece { size, weight }) => Printed::Bar {
            bar: Barred::Piece { size, weight },
        },
        Effect::Bar(Bar::Pulled) => Printed::Bar {
            bar: Barred::Pulled,
        },
        Effect::Began => Printed::Began,
        Effect::Settle(work) => Printed::Settle {
            work: match work {
                Work::BeforeLanding => "Before",
                Work::AfterLast => "After",
            },
        },
        Effect::Landed(last) => Printed::Landed {
            last: last == Last::Whole,
        },
        Effect::Replaced => Printed::Replaced,
        Effect::Ended(how) => {
            let (ended, first) = match how {
                Ended::Whole(FirstWhole::First) => ("Whole", true),
                Ended::Whole(FirstWhole::Again) => ("Whole", false),
                Ended::Cut => ("Cut", false),
                Ended::Refused => ("Refused", false),
            };
            Printed::Ended { ended, first }
        }
        Effect::Compact => Printed::Compact,
        Effect::Wait(t, ms, Arming(arming)) => Printed::Wait {
            timer: timer(t),
            ms,
            arming,
        },
        Effect::Clear(t) => Printed::Clear { timer: timer(t) },
    };
    Some(Out { f, failed })
}
