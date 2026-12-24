use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use suzatary_api::wire::{FoldPayload, NextChange, Order};
use suzatary_todo::wire::todo::{Entry, Fulfillment};
use ts_rs::TS;
use viewtree::machine::Machine;

use crate::link::Link;
use crate::todos::{dated_next, whole};
use crate::zone::{Offset, ms, next_day_ms};

mod stale;
use stale::Banner;

/// The open chain's fold on screen, which the host steps with each reading as it lands
/// (`web/src/app/store.ts`): nothing yet, or one reading's rows, each value as the screen
/// observes it (its whole percent).
#[derive(Debug, Clone, Default, PartialEq, Serialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "OnscreenFold")]
pub(crate) enum Fold {
    #[default]
    Unloaded,
    Shown {
        entries: Vec<Entry>,
        /// The instant the rows were read at.
        at: String,
        by: By,
    },
}

/// Who read the rows: a reader about now, or the device's copy of an earlier fold of the box,
/// which knows only when it was heard.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "OnscreenBy")]
pub(crate) enum By {
    Now(Now),
    Cached {
        #[serde(rename = "fetchedAt")]
        #[ts(type = "number")]
        fetched_at: i64,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(rename = "OnscreenNow")]
pub(crate) struct Now {
    reader: Reader,
    heads: BTreeSet<String>,
    next: Option<NextChange>,
    fresh: Freshness,
}

/// The box, or the tab's own core over the replica it holds.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "OnscreenReader")]
pub(crate) enum Reader {
    Box {
        #[serde(rename = "fetchedAt")]
        #[ts(type = "number")]
        fetched_at: i64,
    },
    Local {
        writes: viewtree::At,
    },
}

/// Whether a reading about now is still current: a failed fetch makes it `Stale`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
pub(crate) enum Freshness {
    Fresh,
    Stale,
}

/// What the host hands in. `order` is how the event's heads stand to those of the fold shown
/// when it is handed in, as the core's worker reads them (`Unknown` beside no reading about now).
#[derive(Debug, Clone, PartialEq, Deserialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "OnscreenEvent")]
pub(crate) enum Event {
    Box {
        chain: String,
        payload: FoldPayload,
        #[serde(rename = "fetchedAt")]
        #[ts(type = "number")]
        fetched_at: i64,
        order: Order,
    },
    Local {
        entries: Vec<Entry>,
        at: String,
        next: Option<NextChange>,
        heads: BTreeSet<String>,
        fresh: Freshness,
        order: Order,
        writes: viewtree::At,
    },
    Cached {
        fold: CachedFold,
    },
    Stale,
    Reset,
}

/// The box's last fold as the device keeps it (`web/src/app/cache.ts` prints and parses it).
#[derive(Debug, Clone, PartialEq, Deserialize, TS)]
pub(crate) struct CachedFold {
    at: String,
    /// Epoch milliseconds on the writer's clock.
    #[serde(rename = "fetchedAt")]
    #[ts(type = "number")]
    fetched_at: i64,
    entries: Vec<Entry>,
}

/// An instant on the device's clock, epoch milliseconds; not `exact` is a bound that may come
/// before anything moves (`web/src/algebra/clock.ts`'s `Next`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "Wake")]
pub(crate) enum Wake {
    Never,
    At {
        #[ts(type = "number")]
        ms: i64,
        exact: bool,
    },
}

impl Wake {
    /// The earlier, exact at one instant where either is.
    fn meet(self, other: Wake) -> Wake {
        match (self, other) {
            (Wake::Never, w) | (w, Wake::Never) => w,
            (Wake::At { ms: a, exact: e }, Wake::At { ms: b, exact: f }) => match a.cmp(&b) {
                std::cmp::Ordering::Less => self,
                std::cmp::Ordering::Greater => other,
                std::cmp::Ordering::Equal => Wake::At {
                    ms: a,
                    exact: e || f,
                },
            },
        }
    }
}

impl Machine for Fold {
    type Event = Event;
    type Question = Question;
    type Answer = Answer;

    fn step(&self, e: Event) -> Option<Fold> {
        match e {
            Event::Box {
                chain,
                payload,
                fetched_at,
                order,
            } => {
                let heads = payload.heads_of(&chain);
                self.show(
                    payload.entries,
                    payload.at,
                    Now {
                        reader: Reader::Box { fetched_at },
                        heads,
                        next: payload.next,
                        fresh: Freshness::Fresh,
                    },
                    order,
                )
            }
            Event::Local {
                entries,
                at,
                next,
                heads,
                fresh,
                order,
                writes,
            } => self.show(
                entries,
                at,
                Now {
                    reader: Reader::Local { writes },
                    heads,
                    next,
                    fresh,
                },
                order,
            ),
            Event::Cached { fold } => match self {
                Fold::Unloaded => Some(shown(
                    fold.entries,
                    fold.at,
                    By::Cached {
                        fetched_at: fold.fetched_at,
                    },
                )),
                Fold::Shown { .. } => None,
            },
            Event::Stale => match self {
                Fold::Shown {
                    entries,
                    at,
                    by:
                        By::Now(
                            now @ Now {
                                fresh: Freshness::Fresh,
                                ..
                            },
                        ),
                } => Some(Fold::Shown {
                    entries: entries.clone(),
                    at: at.clone(),
                    by: By::Now(Now {
                        fresh: Freshness::Stale,
                        ..now.clone()
                    }),
                }),
                Fold::Unloaded
                | Fold::Shown {
                    by:
                        By::Cached { .. }
                        | By::Now(Now {
                            fresh: Freshness::Stale,
                            ..
                        }),
                    ..
                } => None,
            },
            Event::Reset => match self {
                Fold::Unloaded => None,
                Fold::Shown { .. } => Some(Fold::Unloaded),
            },
        }
    }

    fn ask(&self, asked: &Question) -> Answer {
        match asked {
            Question::Wake { now, offsets } => Answer::Wake(self.wake(*now, offsets)),
            Question::Banner { link, offsets } => Answer::Banner(self.banner(link.live(), offsets)),
        }
    }
}

impl Fold {
    fn show(&self, entries: Vec<Entry>, at: String, now: Now, order: Order) -> Option<Fold> {
        if self.replaced_by(&now.reader, order) {
            Some(shown(entries, at, By::Now(now)))
        } else {
            None
        }
    }

    /// Between the box's reading and the tab's own, `own_stays` decides, whichever is shown; of one
    /// reader's two, the causally later stays, of concurrent ones the one shown, and with the order
    /// unknown the later answer is taken (one reader's are asked one at a time). A cache gives way
    /// to any reading about now.
    fn replaced_by(&self, reader: &Reader, order: Order) -> bool {
        match self {
            Fold::Unloaded
            | Fold::Shown {
                by: By::Cached { .. },
                ..
            } => true,
            Fold::Shown {
                by: By::Now(was), ..
            } => match (&was.reader, reader) {
                (Reader::Box { .. }, Reader::Local { writes }) => own_stays(writes, order),
                (Reader::Local { writes }, Reader::Box { .. }) => !own_stays(writes, turned(order)),
                (Reader::Box { .. }, Reader::Box { .. })
                | (Reader::Local { .. }, Reader::Local { .. }) => match order {
                    Order::Same | Order::Above | Order::Unknown => true,
                    Order::Below | Order::Apart => false,
                },
            },
        }
    }

    /// When what is shown next moves: the core's next change, a dated row entering or leaving
    /// the fortnight, or the owner's next midnight, for what is printed to the day. A cached
    /// fold does not know the first, and the box's answer replaces it.
    #[must_use]
    pub(crate) fn wake(&self, now: i64, offsets: &[Offset]) -> Wake {
        match self {
            Fold::Unloaded => Wake::Never,
            Fold::Shown { entries, at, by } => {
                let core = match by {
                    By::Now(Now {
                        next: Some(next), ..
                    }) => ms(&next.at).map_or(Wake::Never, |ms| Wake::At {
                        ms,
                        exact: next.exact,
                    }),
                    By::Now(Now { next: None, .. }) | By::Cached { .. } => Wake::Never,
                };
                let specs = entries
                    .iter()
                    .filter_map(|e| e.authored.as_ref()?.spec.as_deref());
                let dated = ms(at)
                    .and_then(|at| dated_next(specs, at))
                    .map_or(Wake::Never, |ms| Wake::At { ms, exact: true });
                let midnight = Wake::At {
                    ms: next_day_ms(offsets, now),
                    exact: true,
                };
                core.meet(dated).meet(midnight)
            }
        }
    }
}

/// Whether the tab's own reading is shown over the box's, `order` being how its heads stand to the
/// box's. One that holds a write of this tab is, so no answer hides an act; any other only if it
/// is not behind: a replica that does not hold what the box read (`Unknown`) has yet to pull it.
fn own_stays(writes: &viewtree::At, order: Order) -> bool {
    let viewtree::At {
        read,
        waiting,
        refused,
    } = writes;
    let wrote = !(read.values().all(Vec::is_empty) && waiting.is_empty() && refused.is_empty());
    wrote
        || match order {
            Order::Same | Order::Above | Order::Apart => true,
            Order::Below | Order::Unknown => false,
        }
}

/// How `b` stands to `a`, from how `a` stands to `b`.
fn turned(order: Order) -> Order {
    match order {
        Order::Above => Order::Below,
        Order::Below => Order::Above,
        Order::Same | Order::Apart | Order::Unknown => order,
    }
}

fn shown(entries: Vec<Entry>, at: String, by: By) -> Fold {
    let entries = entries
        .into_iter()
        .map(|e| match e.value {
            Some(Fulfillment::Number(v)) => Entry {
                value: Some(Fulfillment::Number(whole(v))),
                ..e
            },
            Some(Fulfillment::Absent(_)) | None => e,
        })
        .collect();
    Fold::Shown { entries, at, by }
}

/// What the host asks of the fold on screen: when it next moves, and whether the page says it
/// is old.
#[derive(Debug, Clone, Deserialize, TS)]
#[serde(tag = "type")]
#[ts(rename = "OnscreenQuestion")]
pub(crate) enum Question {
    Wake {
        #[ts(type = "number")]
        now: i64,
        offsets: Vec<Offset>,
    },
    Banner {
        link: Link,
        offsets: Vec<Offset>,
    },
}

/// Printed as its case's value alone.
#[derive(Debug, Clone, Serialize, TS)]
#[serde(untagged)]
#[ts(rename = "OnscreenAnswer")]
pub(crate) enum Answer {
    Wake(Wake),
    Banner(Banner),
}
#[cfg(test)]
mod tests {
    // The fold on screen over runs of the five events the host hands in, each reading about now
    // ordered against the fold shown as the host orders it (the core's order over a small history):
    // which fold is shown is decided by who read it and what it read, never by which answered last.
    // A wrong rule shows the box's fold over an act the tab just made, or an old fold over a newer:
    // a replica that had not pulled yet took a todo the box had just shown off the page.

    use proptest::prelude::*;
    use serde_json::json;

    use super::*;

    /// A root, two writes in a line, a third beside the second, and a merge of the two.
    fn name(c: char) -> String {
        c.to_string().repeat(64)
    }

    fn rests_on(n: &str) -> Option<Vec<String>> {
        let parents = match n.chars().next() {
            Some('0') => vec![],
            Some('1') => vec![name('0')],
            Some('2' | '3') => vec![name('1')],
            Some('4') => vec![name('2'), name('3')],
            _ => return None,
        };
        (n.len() == 64).then_some(parents)
    }

    /// The core's order (`app/wasm/src/chain.rs`'s `order`) over the history: a set naming what is
    /// not held is unknown to every other.
    fn order(a: &BTreeSet<String>, b: &BTreeSet<String>) -> Order {
        let under = |names: &BTreeSet<String>| -> Option<BTreeSet<String>> {
            let mut seen = BTreeSet::new();
            let mut left: Vec<String> = names.iter().cloned().collect();
            while let Some(n) = left.pop() {
                left.extend(rests_on(&n)?);
                seen.insert(n);
            }
            Some(seen)
        };
        if a == b {
            return Order::Same;
        }
        match (under(a), under(b)) {
            (Some(_), Some(y)) if a.iter().all(|n| y.contains(n)) => Order::Below,
            (Some(x), Some(_)) if b.iter().all(|n| x.contains(n)) => Order::Above,
            (Some(_), Some(_)) => Order::Apart,
            (None, _) | (_, None) => Order::Unknown,
        }
    }

    const CHAIN: &str = "life";

    fn heads(cs: &str) -> BTreeSet<String> {
        cs.chars().map(name).collect()
    }

    /// `9` is held by no history.
    const FRONTIERS: [&str; 7] = ["0", "1", "2", "3", "23", "4", "9"];

    fn entry(todo: &str, value: f64) -> Entry {
        serde_json::from_value(json!({
            "todo": todo, "state": "open", "states": ["open"], "at": "", "claimed": "", "value": value,
            "loop": null, "unlinked": "", "moves": [], "recurring": false, "noted": [], "unconfirmed": false, "conflicts": {},
            "authored": null, "candidates": [], "stream": [],
        }))
        .expect("the fixture is an entry")
    }

    fn entries() -> impl Strategy<Value = Vec<Entry>> {
        prop::collection::btree_map("[a-e]{1,3}", 0u32..=1_000_000, 0..5).prop_map(|m| {
            m.into_iter()
                .map(|(todo, v)| entry(&todo, f64::from(v) / 1e6))
                .collect()
        })
    }

    /// An event before the host orders it against what is shown.
    #[derive(Debug, Clone)]
    enum Act {
        Box(&'static str, Vec<Entry>, i64),
        Local(&'static str, Vec<Entry>, Freshness, Wrote),
        Cached(Vec<Entry>, i64),
        Stale,
        Reset,
    }

    /// What the tab's own reading holds of this tab's writes.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Wrote {
        Nothing,
        Taken,
        Waiting,
        Refused,
    }

    const WROTE: [Wrote; 4] = [Wrote::Nothing, Wrote::Taken, Wrote::Waiting, Wrote::Refused];

    /// As the host prints it (`web/src/stores/remote.ts`'s `writesAt`).
    fn writes(wrote: Wrote) -> viewtree::At {
        let act = vec![name('a')];
        let (tab, waiting, refused) = match wrote {
            Wrote::Nothing => (vec![], vec![], vec![]),
            Wrote::Taken => (act, vec![], vec![]),
            Wrote::Waiting => (act.clone(), act, vec![]),
            Wrote::Refused => (vec![], vec![], act),
        };
        viewtree::At {
            read: [("tab".to_owned(), tab)].into(),
            waiting,
            refused,
        }
    }

    fn act() -> impl Strategy<Value = Act> {
        let frontier = prop::sample::select(FRONTIERS.to_vec());
        let fresh = prop::sample::select(vec![Freshness::Fresh, Freshness::Stale]);
        prop_oneof![
            (frontier.clone(), entries(), 1i64..1000).prop_map(|(h, e, t)| Act::Box(h, e, t)),
            (
                frontier,
                entries(),
                fresh,
                prop::sample::select(WROTE.to_vec())
            )
                .prop_map(|(h, e, f, w)| Act::Local(h, e, f, w)),
            (entries(), 1i64..1000).prop_map(|(e, t)| Act::Cached(e, t)),
            Just(Act::Stale),
            Just(Act::Reset),
        ]
    }

    /// `a` as the host hands it in while `f` is shown: ordered by the core against what is shown.
    fn hand(f: &Fold, a: &Act) -> Event {
        let ordered =
            |h: &str| about_now(f).map_or(Order::Unknown, |was| order(&heads(h), &was.heads));
        match a.clone() {
            Act::Box(h, entries, fetched_at) => Event::Box {
                chain: CHAIN.to_owned(),
                payload: FoldPayload {
                    at: "2026-09-16T09:00:00".to_owned(),
                    read: [(CHAIN.to_owned(), heads(h).into_iter().collect())].into(),
                    entries,
                    failed: vec![],
                    next: None,
                },
                fetched_at,
                order: ordered(h),
            },
            Act::Local(h, entries, fresh, wrote) => Event::Local {
                entries,
                at: "2026-09-16T09:00:00".to_owned(),
                next: None,
                heads: heads(h),
                fresh,
                order: ordered(h),
                writes: writes(wrote),
            },
            Act::Cached(entries, fetched_at) => Event::Cached {
                fold: CachedFold {
                    at: "2026-09-15T09:00:00".to_owned(),
                    fetched_at,
                    entries,
                },
            },
            Act::Stale => Event::Stale,
            Act::Reset => Event::Reset,
        }
    }

    fn apply(f: Fold, a: &Act) -> Fold {
        match f.step(hand(&f, a)) {
            None => f,
            Some(g) => g,
        }
    }

    fn run(acts: &[Act]) -> Fold {
        acts.iter().fold(Fold::Unloaded, apply)
    }

    fn about_now(f: &Fold) -> Option<&Now> {
        match f {
            Fold::Shown {
                by: By::Now(now), ..
            } => Some(now),
            Fold::Unloaded
            | Fold::Shown {
                by: By::Cached { .. },
                ..
            } => None,
        }
    }

    fn fresh(f: &Fold) -> bool {
        matches!(
            f,
            Fold::Shown {
                by: By::Now(Now {
                    fresh: Freshness::Fresh,
                    ..
                }),
                ..
            }
        )
    }

    fn rows(f: &Fold) -> &[Entry] {
        match f {
            Fold::Shown { entries, .. } => entries,
            Fold::Unloaded => &[],
        }
    }

    /// Whether a replica at `own` lacks something the box read at `boxed`.
    fn behind(own: &BTreeSet<String>, boxed: &BTreeSet<String>) -> bool {
        matches!(order(own, boxed), Order::Below | Order::Unknown)
    }

    /// One step of a run as the rules say it: what each event may replace, and that a stale or a
    /// reset fold is not moved again by the same event.
    fn one_step(f: &Fold, a: &Act) -> Result<(), TestCaseError> {
        let stepped = f.step(hand(f, a));
        let after = match &stepped {
            None => f.clone(),
            Some(g) => g.clone(),
        };
        match a {
            Act::Reset => {
                prop_assert_eq!(&after, &Fold::Unloaded);
                prop_assert_eq!(stepped.is_none(), *f == Fold::Unloaded);
                prop_assert_eq!(after.step(Event::Reset), None);
            }
            Act::Stale => {
                prop_assert_eq!(rows(&after), rows(f));
                prop_assert!(!fresh(&after));
                prop_assert_eq!(stepped.is_none(), !fresh(f));
                prop_assert_eq!(after.step(Event::Stale), None);
            }
            Act::Cached(..) => {
                prop_assert_eq!(
                    stepped.is_none(),
                    *f != Fold::Unloaded,
                    "a cache only boots an empty tab"
                );
                prop_assert_eq!(fresh(&after), fresh(f), "a cache is never about now");
            }
            Act::Box(h, ..) | Act::Local(h, ..) => {
                let kept = match (about_now(f), a) {
                    (None, _) => false,
                    (
                        Some(
                            was @ Now {
                                reader: Reader::Box { .. },
                                ..
                            },
                        ),
                        Act::Local(_, _, _, wrote),
                    ) => *wrote == Wrote::Nothing && behind(&heads(h), &was.heads),
                    (
                        Some(
                            was @ Now {
                                reader: Reader::Local { writes: held },
                                ..
                            },
                        ),
                        Act::Box(..),
                    ) => *held != writes(Wrote::Nothing) || !behind(&was.heads, &heads(h)),
                    (Some(was), _) => {
                        matches!(order(&heads(h), &was.heads), Order::Below | Order::Apart)
                    }
                };
                prop_assert_eq!(stepped.is_none(), kept);
            }
        }
        Ok(())
    }

    fn two(f: &Fold, a: &Act, b: &Act) -> Fold {
        apply(apply(f.clone(), a), b)
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(256))]

        /// Every step of a run keeps the rules: the tab's own reading beats the box's unless it is
        /// behind and holds no write of the tab, a cache never replaces a shown fold, stale and
        /// reset are idempotent, and of one reader's two the causally later stays.
        #[test]
        fn every_step_of_a_run_keeps_the_rules(acts in prop::collection::vec(act(), 0..24)) {
            let mut f = Fold::Unloaded;
            for a in &acts {
                one_step(&f, a)?;
                f = apply(f, a);
            }
        }

        /// Which of the box's fold and the tab's own is shown does not hang on which landed first:
        /// one that holds a write of the tab always is, so no box answer hides an act, and one
        /// without is shown unless the box read something the replica does not hold.
        #[test]
        fn the_box_and_the_tab_agree_in_either_order(
            (hb, eb, t) in (prop::sample::select(FRONTIERS.to_vec()), entries(), 1i64..1000),
            (hl, el, wrote) in (prop::sample::select(FRONTIERS.to_vec()), entries(), prop::sample::select(WROTE.to_vec())),
        ) {
            let (b, l) = (Act::Box(hb, eb, t), Act::Local(hl, el, Freshness::Fresh, wrote));
            let f = Fold::Unloaded;
            let boxed = wrote == Wrote::Nothing && behind(&heads(hl), &heads(hb));
            let stays = apply(f.clone(), if boxed { &b } else { &l });
            prop_assert_eq!(&two(&f, &b, &l), &stays);
            prop_assert_eq!(&two(&f, &l, &b), &stays);
        }

        /// Of two folds by one reader, the causally later stays whichever came last; of two
        /// concurrent ones the one shown stays; where the tab holds neither, the later answer.
        #[test]
        fn one_readers_later_fold_stays(
            acts in prop::collection::vec(act(), 0..12),
            (e1, e2, local) in (entries(), entries(), any::<bool>()),
        ) {
            let f = run(&acts);
            let make = |h: &'static str, e: &Vec<Entry>| if local {
                Act::Local(h, e.clone(), Freshness::Fresh, Wrote::Nothing)
            } else {
                Act::Box(h, e.clone(), 1)
            };
            for (below, above) in [("1", "2"), ("2", "4"), ("23", "4"), ("0", "3")] {
                let (a, b) = (make(below, &e1), make(above, &e2));
                prop_assert_eq!(two(&f, &a, &b), two(&f, &b, &a));
            }
            let (x, y) = (make("2", &e1), make("3", &e2));
            prop_assert_eq!(two(&Fold::Unloaded, &x, &y), apply(Fold::Unloaded, &x));
            let (u, v) = (make("9", &e1), make("9", &e2));
            prop_assert_eq!(two(&Fold::Unloaded, &u, &v), apply(Fold::Unloaded, &v));
        }

        /// The fold is held as the screen observes it, so folds alike at the whole percent are one
        /// state.
        #[test]
        fn folds_alike_at_the_whole_percent_are_one(raw in entries()) {
            let whole: Vec<Entry> = raw.iter().map(|e| Entry {
                value: e.value.as_ref().map(|v| match v {
                    Fulfillment::Number(v) => Fulfillment::Number((v.clamp(0.0, 1.0) * 100.0 + 0.5).floor() / 100.0),
                    Fulfillment::Absent(a) => Fulfillment::Absent(*a),
                }),
                ..e.clone()
            }).collect();
            prop_assert_eq!(run(&[Act::Box("1", raw, 1)]), run(&[Act::Box("1", whole, 1)]));
        }

        /// A row's dated edge is when its decay's end enters the fortnight and just after it
        /// leaves, and the fold wakes at the earlier of it and the owner's midnight.
        #[test]
        fn the_dated_edge_wakes_the_fold(hours in 1i64..40 * 24) {
            let from = 1_788_350_400_000; // 2026-09-02T12:00:00Z
            let hour = 3_600_000;
            let end = chrono::DateTime::from_timestamp_millis(from + hours * hour)
                .map(|t| t.naive_utc().format("%Y-%m-%dT%H:%M:%S").to_string());
            let mut dated = entry("t", 0.5);
            dated.authored = serde_json::from_value(json!({
                "rich": {"body": null, "detail": null, "rationale": null, "waiting_on": null,
                    "keys": {"body": null, "detail": null, "rationale": null, "waiting_on": null}},
                "block": {"kind": "todo", "name": "todo"}, "created": "2026-08-30", "body": "b", "text": "b",
                "detail": "", "waiting_on": "", "rationale": [],
                "spec": {"kind": "decay", "start": 0.6, "end": 0.05, "endDate": end, "leadUpHours": 72},
                "actor": "ada", "at": "2026-09-01T09:15:00", "source": null, "subtodos": [],
            })).ok();
            prop_assert!(dated.authored.is_some());
            let f = Fold::Shown {
                entries: vec![dated],
                at: "2026-09-02T12:00:00".to_owned(),
                by: By::Cached { fetched_at: from },
            };
            let fortnight = 14 * 24 * hour;
            let edge = if hours > 14 * 24 { from + hours * hour - fortnight } else { from + hours * hour + 1 };
            let midnight = from + 12 * hour;
            prop_assert_eq!(f.wake(from, &[]), Wake::At { ms: edge.min(midnight), exact: true });
        }
    }

    /// A tab opens on a replica from an earlier visit: the box's rows stay on screen until the pull
    /// lands, and the tab's own reading is shown from then on.
    #[test]
    fn a_replica_that_has_not_pulled_yet_takes_no_row_off_the_page() {
        let own = |h, rows| Act::Local(h, rows, Freshness::Stale, Wrote::Nothing);
        let (old, new) = (
            vec![entry("a", 0.5)],
            vec![entry("a", 0.5), entry("b", 0.5)],
        );
        // `9` is what the box holds and the replica does not yet.
        let boxed = run(&[Act::Box("9", new.clone(), 1)]);
        assert_eq!(rows(&apply(boxed.clone(), &own("1", old))), new);
        let pulled = apply(boxed, &own("9", new.clone()));
        assert_eq!(rows(&pulled), new);
        assert!(matches!(
            about_now(&pulled),
            Some(Now {
                reader: Reader::Local { .. },
                ..
            })
        ));
    }

    /// An instant two hours on is armed two hours on: the core's next change is a UTC point in
    /// time, whatever zone the owner's midnight is read in.
    #[test]
    fn the_cores_next_change_is_armed_as_written() {
        let at = 1_793_493_000_000; // 2026-11-01T00:30:00Z
        let f = apply(Fold::Unloaded, &Act::Box("1", vec![], 1));
        let Fold::Shown {
            entries,
            by: By::Now(now),
            ..
        } = f
        else {
            panic!("a box fold over nothing is shown")
        };
        let next = Fold::Shown {
            entries,
            at: "2026-11-01T00:30:00".to_owned(),
            by: By::Now(Now {
                next: Some(NextChange {
                    at: "2026-11-01T02:30:00".to_owned(),
                    exact: true,
                }),
                ..now
            }),
        };
        assert_eq!(
            next.wake(at, &[]),
            Wake::At {
                ms: at + 2 * 3_600_000,
                exact: true
            }
        );
        assert_eq!(Fold::Unloaded.wake(at, &[]), Wake::Never);
    }

    /// New York's fall-back on 2026-11-01 at 06:00 UTC, and a zone 13:45 ahead.
    fn zones() -> [Vec<Offset>; 3] {
        [
            vec![],
            vec![
                Offset {
                    from: i64::MIN,
                    minutes: -240,
                },
                Offset {
                    from: 1_793_512_800_000,
                    minutes: -300,
                },
            ],
            vec![Offset {
                from: i64::MIN,
                minutes: 13 * 60 + 45,
            }],
        ]
    }

    proptest! {
        /// What is printed to the day moves at the owner's midnight: a shown fold with nothing
        /// sooner wakes at the first instant of the owner's next day, in any of the zones.
        #[test]
        fn a_shown_fold_wakes_at_the_owners_midnight(zone in 0usize..3, t in 1_790_000_000_000i64..1_800_000_000_000) {
            let offsets = &zones()[zone];
            let f = apply(Fold::Unloaded, &Act::Box("1", vec![], 1));
            let Wake::At { ms: next, exact: true } = f.wake(t, offsets) else {
                return Err(TestCaseError::fail("a shown fold wakes"));
            };
            let day = |at: i64| crate::zone::day_ms(offsets, at);
            prop_assert!(next > t && next - t <= 25 * 3_600_000);
            prop_assert_eq!(day(next - 1), day(t));
            prop_assert_eq!(day(next), day(t).succ_opt().expect("a day follows"));
        }
    }
}
