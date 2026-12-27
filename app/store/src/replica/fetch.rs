//! A store's content fetch on a device, as a machine with no IO: which names are read from the
//! device, which go to the box in which answer and when, and when each name a fetch waits on is
//! settled. The host performs each effect and reports how it ended; it keeps a promise per name
//! and settles it as [`Effect::Settle`] says.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;
use ts_rs::TS;

/// Who asks, first to last: a page's own scope, the whole store behind it, or a prefetch ahead
/// of any page. An earlier lane's names go to the box first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, TS)]
#[ts(rename = "FetchLane")]
pub enum Lane {
    First,
    Behind,
    Ahead,
}

impl Lane {
    pub const ALL: [Lane; 3] = [Lane::First, Lane::Behind, Lane::Ahead];

    fn index(self) -> usize {
        match self {
            Lane::First => 0,
            Lane::Behind => 1,
            Lane::Ahead => 2,
        }
    }
}

/// The box's bounds on one answer: at most this many names, and at most this many bytes by the
/// sizes the names were given with, unless one name alone is larger.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounds {
    pub most_names: usize,
    pub most_bytes: u64,
}

/// Where a name stands in the order the whole store is fetched in: structure before every
/// object written at an instant, then the newest written first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Recency {
    Structure,
    /// An instant as text whose order is the instants' order.
    Written(String),
}

/// One name a fetch asks for, with the size the box will answer it in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Node {
    pub name: String,
    pub size: u64,
    pub recency: Recency,
}

/// A device read the machine asked for, named so its end can be reported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct ReadId(pub u64);

/// An answer the machine asked the box for, named so its end can be reported.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct AskId(pub u64);

/// Whether the page the fetch serves is shown: a prefetch asks nothing while it is not.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shown {
    Shown,
    Hidden,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// A fetch of `nodes` in `lane` begun; `lacking` are those of their names the reader lacks.
    Begin {
        lane: Lane,
        nodes: Vec<Node>,
        lacking: BTreeSet<String>,
    },
    Read {
        read: ReadId,
        found: Found,
    },
    Answered {
        ask: AskId,
        answer: Answer,
    },
    Shown(Shown),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    /// The names the device held, which the host has handed to the reader unless the read was a
    /// prefetch's.
    Held(BTreeSet<String>),
    Failed,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// Its objects were admitted and kept, and handed to the reader unless it was a prefetch's.
    Came,
    Failed,
}

/// What the host performs, in the order given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Effect {
    /// Read `names` from the device: their rows, or for a prefetch only which it holds.
    Read {
        read: ReadId,
        lane: Lane,
        names: Vec<String>,
    },
    /// Ask the box for `names`, in name order so one set has one address.
    Ask {
        ask: AskId,
        lane: Lane,
        names: Vec<String>,
    },
    /// Tell the bar that bytes are asked, came or are lost.
    Bar(Bar, u64),
    /// Settle the waits of `names`: they came, or failed by the event this step reports.
    Settle { names: Vec<String>, how: Settled },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "FetchBar")]
pub enum Bar {
    Asked,
    Came,
    Lost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Settled {
    Came,
    Failed,
}

/// An event that names a read or an answer the machine does not have out. It moves nothing.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("no {what} {id} is out")]
pub struct Unexpected {
    what: &'static str,
    id: u64,
}

/// A name a fetch waits on, and the earliest lane a fetch asked it in since it began to wait.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Wait {
    node: Node,
    lane: Lane,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fetch {
    bounds: Bounds,
    waits: BTreeMap<String, Wait>,
    reading: BTreeSet<String>,
    queues: [Vec<Node>; 3],
    reads: BTreeMap<ReadId, (Lane, Vec<Node>)>,
    out: BTreeMap<AskId, (Lane, Vec<String>)>,
    told: BTreeSet<String>,
    shown: Shown,
    next: u64,
}

impl Fetch {
    /// A fetch that waits on nothing, its page hidden until the host says it is shown.
    #[must_use]
    pub fn new(bounds: Bounds) -> Self {
        Fetch {
            bounds,
            waits: BTreeMap::new(),
            reading: BTreeSet::new(),
            queues: [Vec::new(), Vec::new(), Vec::new()],
            reads: BTreeMap::new(),
            out: BTreeMap::new(),
            told: BTreeSet::new(),
            shown: Shown::Hidden,
            next: 0,
        }
    }

    #[must_use]
    pub fn waits(&self, name: &str) -> bool {
        self.waits.contains_key(name)
    }

    #[must_use]
    pub fn queued(&self, lane: Lane) -> usize {
        self.queues[lane.index()].len()
    }

    #[must_use]
    pub fn out(&self) -> usize {
        self.out.len()
    }

    /// The machine's answer to `event`, with at most `at_once` answers out after it.
    ///
    /// # Errors
    /// [`Unexpected`] for an end of a read or an answer that is not out; nothing moves then.
    pub fn step(&mut self, at_once: usize, event: Event) -> Result<Vec<Effect>, Unexpected> {
        let mut fx = Vec::new();
        match event {
            Event::Begin {
                lane,
                nodes,
                lacking,
            } => self.begin(lane, nodes, &lacking, &mut fx),
            Event::Read { read, found } => {
                let (lane, nodes) = self.reads.remove(&read).ok_or(Unexpected {
                    what: "read",
                    id: read.0,
                })?;
                self.read(lane, nodes, found, &mut fx);
            }
            Event::Answered { ask, answer } => {
                let (lane, names) = self.out.remove(&ask).ok_or(Unexpected {
                    what: "answer",
                    id: ask.0,
                })?;
                self.answered(lane, &names, answer, &mut fx);
            }
            Event::Shown(s) => self.shown = s,
        }
        self.pump(at_once, &mut fx);
        Ok(fx)
    }

    fn begin(
        &mut self,
        lane: Lane,
        nodes: Vec<Node>,
        lacking: &BTreeSet<String>,
        fx: &mut Vec<Effect>,
    ) {
        let mut named = BTreeSet::new();
        let lacking: Vec<Node> = nodes
            .into_iter()
            .filter(|n| lacking.contains(&n.name) && named.insert(n.name.clone()))
            .collect();
        let mut fresh = Vec::new();
        for n in &lacking {
            match self.waits.entry(n.name.clone()) {
                Entry::Occupied(mut w) => w.get_mut().lane = w.get().lane.min(lane),
                Entry::Vacant(v) => {
                    v.insert(Wait {
                        node: n.clone(),
                        lane,
                    });
                    fresh.push(n.clone());
                }
            }
        }
        // A name a later lane queued is read from the device again: a prefetch's read may
        // predate another tab's keep.
        let mut moved = Vec::new();
        for later in Lane::ALL.into_iter().filter(|l| *l > lane) {
            let (going, staying) = std::mem::take(&mut self.queues[later.index()])
                .into_iter()
                .partition(|n| named.contains(&n.name));
            self.queues[later.index()] = staying;
            moved.extend::<Vec<Node>>(going);
        }
        self.read_in(lane, fresh.into_iter().chain(moved).collect(), fx);
        if lane != Lane::Ahead {
            let unread: Vec<&Node> = lacking
                .iter()
                .filter(|n| !self.reading.contains(&n.name))
                .collect();
            self.tell(unread, fx);
        }
    }

    fn read_in(&mut self, lane: Lane, nodes: Vec<Node>, fx: &mut Vec<Effect>) {
        if nodes.is_empty() {
            return;
        }
        let id = ReadId(self.id());
        let names: Vec<String> = nodes.iter().map(|n| n.name.clone()).collect();
        self.reading.extend(names.iter().cloned());
        fx.push(Effect::Read {
            read: id,
            lane,
            names,
        });
        self.reads.insert(id, (lane, nodes));
    }

    fn read(&mut self, lane: Lane, nodes: Vec<Node>, found: Found, fx: &mut Vec<Effect>) {
        let names: Vec<String> = nodes.iter().map(|n| n.name.clone()).collect();
        for n in &names {
            self.reading.remove(n);
        }
        let present = match found {
            Found::Held(present) => present,
            Found::Failed => {
                self.said(&names, Bar::Lost, fx);
                self.settle(&names, Settled::Failed, fx);
                return;
            }
        };
        let (held, lacking): (Vec<Node>, Vec<Node>) =
            nodes.into_iter().partition(|n| present.contains(&n.name));
        let held: Vec<String> = held.into_iter().map(|n| n.name).collect();
        self.came(lane, &held, fx);
        let mut told = Vec::new();
        for (wait, n) in lacking
            .into_iter()
            .filter_map(|n| Some((self.waits.get(&n.name)?.lane, n)))
        {
            if wait != Lane::Ahead {
                told.push(n.clone());
            }
            self.queues[wait.index()].push(n);
        }
        self.tell(told.iter().collect(), fx);
        self.queues[Lane::Behind.index()].sort_by(|x, y| newest(&x.recency, &y.recency));
    }

    /// `names` are on the device, and with the reader unless `from` is a prefetch's lane: then a
    /// name that waits in an earlier lane is read again in that lane, which hands it over.
    fn came(&mut self, from: Lane, names: &[String], fx: &mut Vec<Effect>) {
        self.said(names, Bar::Came, fx);
        let (again, handed): (Vec<String>, Vec<String>) = names.iter().cloned().partition(|n| {
            from == Lane::Ahead && self.waits.get(n).is_some_and(|w| w.lane != Lane::Ahead)
        });
        self.settle(&handed, Settled::Came, fx);
        for lane in [Lane::First, Lane::Behind] {
            let nodes = again
                .iter()
                .filter_map(|n| self.waits.get(n))
                .filter(|w| w.lane == lane)
                .map(|w| w.node.clone())
                .collect();
            self.read_in(lane, nodes, fx);
        }
    }

    fn answered(&mut self, lane: Lane, names: &[String], answer: Answer, fx: &mut Vec<Effect>) {
        match answer {
            Answer::Came => self.came(lane, names, fx),
            Answer::Failed => {
                self.said(names, Bar::Lost, fx);
                let mut failed = names.to_vec();
                if lane == Lane::Ahead {
                    let dropped = std::mem::take(&mut self.queues[Lane::Ahead.index()]);
                    failed.extend(dropped.into_iter().map(|n| n.name));
                }
                self.settle(&failed, Settled::Failed, fx);
            }
        }
    }

    fn id(&mut self) -> u64 {
        self.next += 1;
        self.next
    }

    /// Tells the bar the bytes of those of `nodes` it was not told of.
    fn tell(&mut self, nodes: Vec<&Node>, fx: &mut Vec<Effect>) {
        let bytes: u64 = nodes
            .into_iter()
            .filter(|n| self.told.insert(n.name.clone()))
            .map(|n| n.size)
            .sum();
        if bytes > 0 {
            fx.push(Effect::Bar(Bar::Asked, bytes));
        }
    }

    /// Tells the bar that the bytes of those of `names` it was told of came or are lost.
    fn said(&mut self, names: &[String], how: Bar, fx: &mut Vec<Effect>) {
        let bytes: u64 = names
            .iter()
            .filter(|n| self.told.remove(*n))
            .map(|n| self.waits.get(n).map_or(0, |w| w.node.size))
            .sum();
        if bytes > 0 {
            fx.push(Effect::Bar(how, bytes));
        }
    }

    fn settle(&mut self, names: &[String], how: Settled, fx: &mut Vec<Effect>) {
        let names: Vec<String> = names
            .iter()
            .filter(|n| self.waits.remove(*n).is_some())
            .cloned()
            .collect();
        if !names.is_empty() {
            fx.push(Effect::Settle { names, how });
        }
    }

    fn lane(&self) -> Option<Lane> {
        let queued = |l: Lane| !self.queues[l.index()].is_empty();
        if queued(Lane::First) {
            Some(Lane::First)
        } else if queued(Lane::Behind) {
            Some(Lane::Behind)
        } else if queued(Lane::Ahead) && self.out.is_empty() && self.shown == Shown::Shown {
            Some(Lane::Ahead)
        } else {
            None
        }
    }

    fn pump(&mut self, at_once: usize, fx: &mut Vec<Effect>) {
        while self.out.len() < at_once
            && let Some(lane) = self.lane()
        {
            let queue = &mut self.queues[lane.index()];
            let mut names = batch(self.bounds, queue);
            let going: BTreeSet<&String> = names.iter().collect();
            queue.retain(|n| !going.contains(&n.name));
            names.sort();
            let id = AskId(self.id());
            self.out.insert(id, (lane, names.clone()));
            fx.push(Effect::Ask {
                ask: id,
                lane,
                names,
            });
        }
    }
}

/// The names of the longest run from the front of `queue` within `bounds`, one alone whatever
/// its size.
fn batch(bounds: Bounds, queue: &[Node]) -> Vec<String> {
    let mut out = Vec::new();
    let mut bytes = 0u64;
    for n in queue {
        if !out.is_empty()
            && (out.len() == bounds.most_names || bytes.saturating_add(n.size) > bounds.most_bytes)
        {
            break;
        }
        out.push(n.name.clone());
        bytes = bytes.saturating_add(n.size);
    }
    out
}

/// The whole store's order: structure first, then the newest written first.
fn newest(x: &Recency, y: &Recency) -> std::cmp::Ordering {
    match (x, y) {
        (Recency::Structure, Recency::Structure) => std::cmp::Ordering::Equal,
        (Recency::Structure, Recency::Written(_)) => std::cmp::Ordering::Less,
        (Recency::Written(_), Recency::Structure) => std::cmp::Ordering::Greater,
        (Recency::Written(a), Recency::Written(b)) => b.cmp(a),
    }
}
