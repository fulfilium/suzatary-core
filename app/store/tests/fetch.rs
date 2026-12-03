//! The content fetch's laws, over a device store, a reader and a box that answer each read and
//! each answer late, in any order, or not at all, and fail any of them. Fetches begin in every
//! lane at any time, the page is shown and hidden, and the bound of answers out moves.
//!
//! (a) Every name a fetch waits on is settled once, and a calm world settles every one.
//! (b) An answer holds at most the bound's names and bytes, unless it holds one name, in name
//!     order; no name is in two answers out, or out while it is read from the device; and a name
//!     goes to the box at most once while it waits.
//! (c) A name goes to the box in the earliest lane a fetch asked it in while it waits; and
//!     nothing that may go waits: after every step either the bound of answers is out, or no
//!     page's or store's name is queued, and a prefetch's name is queued only while an answer is
//!     out or the page is hidden.
//! (d) A prefetch's answer goes out only while no other answer is out and the page is shown.
//! (e) Every byte the bar is told is asked is later said to have come or to be lost.
//! (f) An end of a read or an answer that is not out is named and moves nothing.
//! (g) A name a `First` or `Behind` fetch waits on settles `Came` only once the reader holds it.

use std::collections::{BTreeMap, BTreeSet};

use proptest::prelude::*;
use proptest::test_runner::FileFailurePersistence;

use suzatary_store::replica::fetch::{
    Answer, AskId, Bar, Bounds, Effect, Event, Fetch, Found, Lane, Node, ReadId, Recency, Settled,
    Shown,
};

const BOUNDS: Bounds = Bounds {
    most_names: 3,
    most_bytes: 100,
};
const NAMES: usize = 12;

fn name(i: usize) -> String {
    format!("{i:02}")
}

#[derive(Debug, Clone)]
enum Act {
    Begin {
        lane: Lane,
        picks: Vec<usize>,
    },
    Read {
        at: usize,
        fails: bool,
    },
    Answer {
        at: usize,
        fails: bool,
    },
    Show(bool),
    Bound(usize),
    /// Another tab kept a name on the device.
    Kept(usize),
    /// An end of a read or an answer the machine never asked for.
    Stray(u64),
}

fn lane() -> impl Strategy<Value = Lane> {
    prop_oneof![Just(Lane::First), Just(Lane::Behind), Just(Lane::Ahead)]
}

fn act() -> impl Strategy<Value = Act> {
    prop_oneof![
        3 => (lane(), prop::collection::vec(0..NAMES, 1..6)).prop_map(|(lane, picks)| Act::Begin { lane, picks }),
        3 => (any::<usize>(), prop::bool::weighted(0.2)).prop_map(|(at, fails)| Act::Read { at, fails }),
        4 => (any::<usize>(), prop::bool::weighted(0.2)).prop_map(|(at, fails)| Act::Answer { at, fails }),
        1 => any::<bool>().prop_map(Act::Show),
        1 => (1usize..5).prop_map(Act::Bound),
        1 => (0..NAMES).prop_map(Act::Kept),
        1 => (1000u64..1010).prop_map(Act::Stray),
    ]
}

fn catalogue() -> impl Strategy<Value = Vec<Node>> {
    prop::collection::vec((1u64..130, prop::option::of(0u8..20)), NAMES).prop_map(|v| {
        v.into_iter()
            .enumerate()
            .map(|(i, (size, at))| Node {
                name: name(i),
                size,
                recency: at.map_or(Recency::Structure, |a| Recency::Written(format!("{a:02}"))),
            })
            .collect()
    })
}

enum End {
    Read(ReadId),
    Ask(AskId),
}

struct World {
    fetch: Fetch,
    nodes: Vec<Node>,
    device: BTreeSet<String>,
    reader: BTreeSet<String>,
    reads: BTreeMap<ReadId, (Lane, Vec<String>)>,
    asks: BTreeMap<AskId, (Lane, Vec<String>)>,
    waiting: BTreeSet<String>,
    /// Each waiting name's earliest lane a fetch asked it in.
    earliest: BTreeMap<String, Lane>,
    /// The names asked of the box since each began to wait.
    asked: BTreeSet<String>,
    told: u64,
    shown: Shown,
    at_once: usize,
}

impl World {
    fn new(nodes: Vec<Node>, device: BTreeSet<String>) -> Self {
        World {
            fetch: Fetch::new(BOUNDS),
            nodes,
            device,
            reader: BTreeSet::new(),
            reads: BTreeMap::new(),
            asks: BTreeMap::new(),
            waiting: BTreeSet::new(),
            earliest: BTreeMap::new(),
            asked: BTreeSet::new(),
            told: 0,
            shown: Shown::Hidden,
            at_once: 2,
        }
    }

    fn size(&self, n: &str) -> u64 {
        self.nodes
            .iter()
            .find(|x| x.name == n)
            .map_or(0, |x| x.size)
    }

    fn step(&mut self, event: Event) -> Result<(), TestCaseError> {
        let before = self.fetch.clone();
        let end = match &event {
            Event::Read { read, .. } => Some(End::Read(*read)),
            Event::Answered { ask, .. } => Some(End::Ask(*ask)),
            Event::Begin { .. } | Event::Shown(_) => None,
        };
        let stray = match &end {
            Some(End::Read(r)) => !self.reads.contains_key(r),
            Some(End::Ask(a)) => !self.asks.contains_key(a),
            None => false,
        };
        let begun: Vec<(String, Lane)> = match &event {
            Event::Begin { lacking, lane, .. } => {
                lacking.iter().map(|n| (n.clone(), *lane)).collect()
            }
            _ => Vec::new(),
        };
        let Ok(fx) = self.fetch.step(self.at_once, event) else {
            prop_assert!(stray, "(f) an end of what is out is no error");
            prop_assert_eq!(&self.fetch, &before, "(f) a stray end moves nothing");
            return Ok(());
        };
        prop_assert!(!stray, "(f) a stray end is named");
        match &end {
            Some(End::Read(r)) => drop(self.reads.remove(r)),
            Some(End::Ask(a)) => drop(self.asks.remove(a)),
            None => {}
        }
        for (n, lane) in begun {
            self.waiting.insert(n.clone());
            let e = self.earliest.entry(n).or_insert(lane);
            *e = (*e).min(lane);
        }
        for f in fx {
            self.effect(f)?;
        }
        self.nothing_waits()
    }

    fn effect(&mut self, f: Effect) -> Result<(), TestCaseError> {
        match f {
            Effect::Read { read, lane, names } => {
                for n in &names {
                    prop_assert!(self.waiting.contains(n), "a read is of a waiting name");
                    prop_assert!(
                        !self.asks.values().any(|(_, a)| a.contains(n)),
                        "(b) a name out is not read"
                    );
                }
                self.reads.insert(read, (lane, names));
            }
            Effect::Ask { ask, lane, names } => self.ask(ask, lane, names)?,
            Effect::Bar(Bar::Asked, b) => self.told += b,
            Effect::Bar(Bar::Came | Bar::Lost, b) => {
                prop_assert!(b <= self.told, "(e) no more said than told");
                self.told -= b;
            }
            Effect::Settle { names, how } => {
                for n in &names {
                    prop_assert!(
                        how == Settled::Failed
                            || self.earliest.get(n) == Some(&Lane::Ahead)
                            || self.reader.contains(n),
                        "(g) {} came and the reader lacks it",
                        n
                    );
                    prop_assert!(self.waiting.remove(n), "(a) {} settled once", n);
                    self.earliest.remove(n);
                    self.asked.remove(n);
                }
            }
        }
        Ok(())
    }

    fn ask(&mut self, ask: AskId, lane: Lane, names: Vec<String>) -> Result<(), TestCaseError> {
        prop_assert!(!names.is_empty());
        prop_assert!(names.windows(2).all(|w| w[0] < w[1]), "(b) in name order");
        let bytes: u64 = names.iter().map(|n| self.size(n)).sum();
        prop_assert!(
            names.len() == 1 || (names.len() <= BOUNDS.most_names && bytes <= BOUNDS.most_bytes),
            "(b) within the bounds"
        );
        if lane == Lane::Ahead {
            prop_assert!(self.asks.is_empty(), "(d) a prefetch goes out alone");
            prop_assert_eq!(self.shown, Shown::Shown, "(d) a prefetch goes out shown");
        }
        for n in &names {
            prop_assert!(self.waiting.contains(n), "an ask is of a waiting name");
            prop_assert_eq!(
                self.earliest.get(n),
                Some(&lane),
                "(c) {} goes in its earliest lane",
                n
            );
            prop_assert!(
                self.asked.insert(n.clone()),
                "(b) {} asked twice while it waits",
                n
            );
            prop_assert!(
                !self.asks.values().any(|(_, a)| a.contains(n)),
                "(b) a name is in one answer out"
            );
            prop_assert!(
                !self.reads.values().any(|(_, r)| r.contains(n)),
                "(b) a name read is not out"
            );
        }
        self.asks.insert(ask, (lane, names));
        prop_assert!(self.asks.len() <= self.at_once, "(c) at most the bound out");
        Ok(())
    }

    fn nothing_waits(&self) -> Result<(), TestCaseError> {
        for n in &self.waiting {
            prop_assert!(
                self.fetch.waits(n),
                "the machine waits on what the world waits on"
            );
        }
        prop_assert_eq!(self.fetch.out(), self.asks.len());
        let full = self.asks.len() >= self.at_once;
        prop_assert!(
            full || self.fetch.queued(Lane::First) + self.fetch.queued(Lane::Behind) == 0,
            "(c) a page's name waits while an answer may go"
        );
        prop_assert!(
            full || self.fetch.queued(Lane::Ahead) == 0
                || !self.asks.is_empty()
                || self.shown == Shown::Hidden,
            "(c) a prefetch waits while it may go"
        );
        Ok(())
    }

    fn act(&mut self, a: Act) -> Result<(), TestCaseError> {
        match a {
            Act::Begin { lane, picks } => {
                let nodes: Vec<Node> = picks.iter().map(|i| self.nodes[*i].clone()).collect();
                let lacking = nodes
                    .iter()
                    .map(|n| n.name.clone())
                    .filter(|n| !self.reader.contains(n))
                    .collect();
                self.step(Event::Begin {
                    lane,
                    nodes,
                    lacking,
                })
            }
            Act::Read { at, fails } => {
                let Some(read) = self.reads.keys().nth(at % self.reads.len().max(1)).copied()
                else {
                    return Ok(());
                };
                self.end_read(read, fails)
            }
            Act::Answer { at, fails } => {
                let Some(ask) = self.asks.keys().nth(at % self.asks.len().max(1)).copied() else {
                    return Ok(());
                };
                self.end_ask(ask, fails)
            }
            Act::Show(on) => {
                self.shown = if on { Shown::Shown } else { Shown::Hidden };
                self.step(Event::Shown(self.shown))
            }
            Act::Bound(n) => {
                self.at_once = n;
                Ok(())
            }
            Act::Kept(i) => {
                self.device.insert(name(i));
                Ok(())
            }
            Act::Stray(id) => {
                self.step(Event::Read {
                    read: ReadId(id),
                    found: Found::Failed,
                })?;
                self.step(Event::Answered {
                    ask: AskId(id),
                    answer: Answer::Came,
                })
            }
        }
    }

    fn end_read(&mut self, read: ReadId, fails: bool) -> Result<(), TestCaseError> {
        let (lane, names) = self.reads.get(&read).cloned().expect("out");
        let found = if fails {
            Found::Failed
        } else {
            let held: BTreeSet<String> = names
                .iter()
                .filter(|n| self.device.contains(*n))
                .cloned()
                .collect();
            if lane != Lane::Ahead {
                self.reader.extend(held.iter().cloned());
            }
            Found::Held(held)
        };
        self.step(Event::Read { read, found })
    }

    fn end_ask(&mut self, ask: AskId, fails: bool) -> Result<(), TestCaseError> {
        let (lane, names) = self.asks.get(&ask).cloned().expect("out");
        let answer = if fails {
            Answer::Failed
        } else {
            self.device.extend(names.iter().cloned());
            if lane != Lane::Ahead {
                self.reader.extend(names.iter().cloned());
            }
            Answer::Came
        };
        self.step(Event::Answered { ask, answer })
    }

    /// Shown, every read and answer ending well, until nothing is out.
    fn calm(&mut self) -> Result<(), TestCaseError> {
        self.at_once = self.at_once.max(1);
        self.shown = Shown::Shown;
        self.step(Event::Shown(Shown::Shown))?;
        for _ in 0..10_000 {
            if let Some(read) = self.reads.keys().next().copied() {
                self.end_read(read, false)?;
            } else if let Some(ask) = self.asks.keys().next().copied() {
                self.end_ask(ask, false)?;
            } else {
                break;
            }
        }
        prop_assert!(
            self.reads.is_empty() && self.asks.is_empty(),
            "the calm ends"
        );
        prop_assert!(
            self.waiting.is_empty(),
            "(a) a calm world settles every wait: {:?}",
            self.waiting
        );
        prop_assert_eq!(self.told, 0, "(e) every byte told is said");
        for l in Lane::ALL {
            prop_assert_eq!(self.fetch.queued(l), 0);
        }
        Ok(())
    }
}

fn run(nodes: Vec<Node>, device: BTreeSet<usize>, acts: Vec<Act>) -> Result<(), TestCaseError> {
    let mut w = World::new(nodes, device.into_iter().map(name).collect());
    for a in acts {
        w.act(a)?;
    }
    w.calm()
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 512,
        failure_persistence: Some(Box::new(FileFailurePersistence::Direct("tests/fetch.proptest-regressions"))),
        ..ProptestConfig::default()
    })]

    #[test]
    fn every_wait_settles_within_the_bounds_and_nothing_that_may_go_waits(
        nodes in catalogue(),
        device in prop::collection::btree_set(0..NAMES, 0..NAMES),
        acts in prop::collection::vec(act(), 0..60),
    ) {
        run(nodes, device, acts)?;
    }
}

#[test]
fn a_failed_prefetch_fails_the_prefetch_queued_behind_it() {
    let nodes: Vec<Node> = (0..4)
        .map(|i| Node {
            name: name(i),
            size: 100,
            recency: Recency::Structure,
        })
        .collect();
    let mut f = Fetch::new(BOUNDS);
    let fx = f
        .step(1, Event::Shown(Shown::Shown))
        .and_then(|_| {
            f.step(
                1,
                Event::Begin {
                    lane: Lane::Ahead,
                    nodes: nodes.clone(),
                    lacking: nodes.iter().map(|n| n.name.clone()).collect(),
                },
            )
        })
        .expect("a begin is no error");
    let Some(Effect::Read { read, .. }) = fx.last().cloned() else {
        panic!("a read of the device first: {fx:?}")
    };
    let fx = f
        .step(
            1,
            Event::Read {
                read,
                found: Found::Held(BTreeSet::new()),
            },
        )
        .expect("the read is out");
    let asks: Vec<AskId> = fx
        .iter()
        .filter_map(|e| match e {
            Effect::Ask { ask, .. } => Some(*ask),
            _ => None,
        })
        .collect();
    assert_eq!(asks.len(), 1, "one prefetch answer out: {fx:?}");
    let fx = f
        .step(
            1,
            Event::Answered {
                ask: asks[0],
                answer: Answer::Failed,
            },
        )
        .expect("the answer is out");
    assert_eq!(
        fx,
        vec![Effect::Settle {
            names: (0..4).map(name).collect(),
            how: Settled::Failed,
        }],
        "the failed answer's name and the three queued behind it fail, and nothing more goes"
    );
}
