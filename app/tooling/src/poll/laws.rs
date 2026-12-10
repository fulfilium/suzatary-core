//! The six facts of the plan's section 10 over recorded answers (`tests/queue/`, invented in
//! GitHub's shape), and the step's laws over runs of a simulated queue.

use crate::data::{Beside, Data};
use crate::instant::Instant;
use crate::oid::Oid;
use crate::poll::{Next, Poll, Posting, Why, step};
use crate::queue::{Admission, CONTEXT, Head, Posted, Queue, Unit};
use crate::reading::Judged;
use crate::row::Line;
use crate::settings::{RULESET, Settings};
use crate::{Outcome, Reading, Row};
use proptest::prelude::*;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::hash::{DefaultHasher, Hash, Hasher};

fn answer(name: &str) -> String {
    let path = format!("{}/tests/queue/{name}.json", env!("CARGO_MANIFEST_DIR"));
    std::fs::read_to_string(&path).expect("a recorded answer")
}

/// A recorded answer, every pull request head of it admitted.
fn recorded(name: &str) -> Queue {
    Queue::parse(&answer(name), |_| true).expect("the answer parses")
}

/// The commit or tree `<kind><n>` of the recorded answers.
fn oid(kind: char, n: u32) -> Oid {
    Oid::parse(&format!("{:0>40}", format!("{kind}{n}"))).expect("an oid")
}

/// The step over `queue`, with the live half's readings of the entries' heads by number.
fn poll(queue: &Queue, judged: &[(u32, Outcome)]) -> Poll {
    step(queue, |head| {
        judged
            .iter()
            .find(|(n, _)| head.tree == oid('b', *n))
            .map_or(Reading::Unjudged, |(_, outcome)| Reading::Agreed(*outcome))
    })
}

/// Each posting as (entry number, state, why).
fn said(poll: &Poll) -> Vec<(u32, Outcome, Why)> {
    let number = |head: &Head| {
        (1..10)
            .find(|n| head.commit == oid('a', *n))
            .expect("an entry")
    };
    poll.posts
        .iter()
        .map(|p| (number(&p.head), p.state, p.why))
        .collect()
}

fn judges(queue: &Queue, n: u32) -> Next {
    let unit = queue.units.iter().find(|u| u.head.commit == oid('a', n));
    Next::Judge(unit.expect("a unit").head.clone())
}

const GREEN: Outcome = Outcome::Green;
const RED: Outcome = Outcome::Red;

/// Fact 1: a commit status `live`, posted on a queue head's commit, satisfies the queue; the
/// branch the head is read from is its `gh-readonly-queue` branch.
#[test]
fn fact_1_the_box_posts_the_status_live_on_the_queue_heads_commit() {
    let queue = recorded("three");
    assert_eq!(CONTEXT, "live");
    let posts = poll(&queue, &[(3, GREEN)]).posts;
    assert_eq!(posts.len(), 1);
    assert_eq!(posts[0].head.commit, oid('a', 3));
    assert_eq!(posts[0].head.branch, format!("pr-3-{}", oid('e', 3)));
}

/// Fact 2: the ruleset that worked: a grouped queue, its timeout as given, and in shadow no
/// required status.
#[test]
fn fact_2_the_ruleset_is_the_experiments_with_live_not_required() {
    let ruleset = Settings::new(41, 40).expect("above the least").ruleset();
    assert_eq!(ruleset["name"], RULESET);
    let queue = &ruleset["rules"][0];
    assert_eq!(queue["type"], "merge_queue");
    let p = &queue["parameters"];
    assert_eq!(p["grouping_strategy"], "HEADGREEN");
    let sizes = [
        ("min_entries_to_merge", 3),
        ("max_entries_to_merge", 5),
        ("min_entries_to_merge_wait_minutes", 2),
        ("max_entries_to_build", 5),
        ("check_response_timeout_minutes", 41),
    ];
    for (name, n) in sizes {
        assert_eq!(p[name], n, "{name}");
    }
    let rules = ruleset["rules"].as_array().expect("rules");
    assert!(rules.iter().all(|r| r["type"] != "required_status_checks"));
}

/// The status check timeout exceeds the live half plus one poll, the live half's time taken from
/// the gate's own step rows, each step's longest; a kept step has no time, and a timeout below the
/// least is refused.
#[test]
fn the_timeout_exceeds_the_live_half_plus_one_poll() {
    let live: Vec<&str> = crate::steps::table::STEPS
        .iter()
        .filter(|s| s.half == crate::Half::Live)
        .map(|s| s.name)
        .collect();
    let (first, rest) = live.split_first().expect("the live half has steps");
    let rows = |seconds: u64| -> String {
        rest.iter().fold(String::new(), |mut out, name| {
            let _ = writeln!(out, "{name:<16} ok  {seconds:>4}s");
            out
        })
    };
    let logs = [
        format!(
            "==> {first}: ok   900s\n{first:<16} ok    900s\n{}",
            rows(10)
        ),
        format!(
            "{first:<16} FAILED (1)  1000s\n{first:<16} ok  kept\n{}",
            rows(20)
        ),
    ];
    let poll = std::time::Duration::from_mins(1);
    let least = Settings::least(&logs, poll).expect("timed");
    let rest = u64::try_from(rest.len()).expect("a few steps");
    assert_eq!(least, (1000 + 20 * rest + 60) / 60 + 1);
    assert!(Settings::new(least - 1, least).is_err());
    assert!(Settings::new(least, least).is_ok());
    let untimed = [format!("{first:<16} ok    900s\n")];
    assert!(
        Settings::least(&untimed, poll).is_err(),
        "the other live steps are untimed"
    );
}

/// A step's row is read by its shape: `ok`, `FAILED (<code>)` and `missed (<code>)` each give the
/// seconds, whatever the step is named; a kept step and any other line give none.
#[test]
fn a_step_row_is_read_in_each_of_its_three_forms() {
    let rows = [
        ("live-all         ok    900s", Some(("live-all", 900))),
        (
            "live-all         ok    900s (2 of 4 units)",
            Some(("live-all", 900)),
        ),
        ("3s               FAILED (101)    12s", Some(("3s", 12))),
        ("push-dry         missed (75)     7s", Some(("push-dry", 7))),
        ("deploy-build     ok  kept", None),
        ("==> live-all: ok   900s", None),
        ("live-all         FAILED (x)   12s", None),
        ("live-all         passed   12s", None),
    ];
    for (line, want) in rows {
        assert_eq!(crate::settings::timed(line), want, "{line}");
    }
}

/// Fact 3: one `success` on the deepest head merges a group of three, so a green train is
/// judged once, at its deepest head.
#[test]
fn fact_3_a_green_train_is_judged_once_at_its_deepest_head() {
    let queue = recorded("three");
    let first = poll(&queue, &[]);
    assert_eq!(first.next, judges(&queue, 3));
    assert!(first.posts.is_empty());
    let then = poll(&queue, &[(3, GREEN)]);
    assert_eq!(said(&then), [(3, GREEN, Why::Passed)]);
    assert_eq!(then.next, Next::Idle);
}

/// Fact 4: a `failure` on the deepest head ejects nothing, so a red train is searched in
/// `bisect`'s order and every head gets a status.
#[test]
fn fact_4_a_red_train_is_bisected_and_every_head_gets_a_status() {
    let queue = recorded("three");
    let red = poll(&queue, &[(3, RED)]);
    assert_eq!(said(&red), [(3, RED, Why::Failed)]);
    assert_eq!(red.next, judges(&queue, 1));
    let mid = poll(&queue, &[(3, RED), (1, GREEN)]);
    assert_eq!(said(&mid), [(1, GREEN, Why::Passed), (3, RED, Why::Failed)]);
    assert_eq!(mid.next, judges(&queue, 2));
    let found = poll(&queue, &[(3, RED), (1, GREEN), (2, RED)]);
    let every = [
        (1, GREEN, Why::Passed),
        (2, RED, Why::Failed),
        (3, RED, Why::Failed),
    ];
    assert_eq!(said(&found), every);
    assert_eq!(found.next, Next::Idle);
}

/// Fact 5: the queue's rule refuses a direct push once the bypass list is empty; in shadow an
/// administrator keeps the bypass, so the train's publish still moves master.
#[test]
fn fact_5_the_shadow_keeps_the_administrators_bypass_past_the_queue() {
    let ruleset = Settings::new(40, 40).expect("at the least").ruleset();
    let bypass = ruleset["bypass_actors"].as_array().expect("a list");
    assert_eq!(bypass.len(), 1);
    assert_eq!(bypass[0]["actor_type"], "RepositoryRole");
    assert_eq!(bypass[0]["actor_id"], 5);
    let rules = ruleset["rules"].as_array().expect("rules");
    let kinds: Vec<&str> = rules.iter().filter_map(|r| r["type"].as_str()).collect();
    assert_eq!(
        kinds,
        ["merge_queue"],
        "no review is required: core has one login"
    );
}

/// Fact 6: a native stack enters and leaves the queue as one: it is one unit, judged and posted
/// at its top, and a red stack fails whole.
#[test]
fn fact_6_a_stack_moves_as_one() {
    let queue = recorded("stack");
    let prs: Vec<&[u32]> = queue.units.iter().map(|u| u.prs.as_slice()).collect();
    assert_eq!(prs, [&[4, 5][..], &[6]]);
    let red = poll(&queue, &[(6, RED), (5, RED)]);
    assert_eq!(said(&red), [(5, RED, Why::Failed), (6, RED, Why::Failed)]);
    assert_eq!(red.next, Next::Idle);
    assert_eq!(poll(&queue, &[(6, RED)]).next, judges(&queue, 5));
}

/// A head gone from the queue was ejected: the step neither judges nor posts it.
#[test]
fn a_head_that_vanished_is_dropped() {
    let before = poll(&recorded("three"), &[(3, RED)]);
    assert_eq!(said(&before), [(3, RED, Why::Failed)]);
    let queue = recorded("ejected");
    let after = poll(&queue, &[(3, RED)]);
    assert!(after.posts.is_empty());
    assert_eq!(after.next, judges(&queue, 2));
}

/// The box runs no head at or behind an entry whose pull request head the maintainer did not
/// admit as it stands: a commit pushed after the admission is another head. An entry whose head
/// no queue branch names is not built yet, and neither is any entry behind it.
#[test]
fn the_box_runs_nothing_of_an_unadmitted_or_unbuilt_entry() {
    let admitted = [oid('e', 1), oid('e', 3)];
    let queue = Queue::parse(&answer("three"), |head| admitted.contains(head)).expect("parses");
    let first = poll(&queue, &[]);
    let refused = [(2, RED, Why::Unadmitted), (3, RED, Why::BehindUnadmitted)];
    assert_eq!(said(&first), refused);
    assert_eq!(first.next, judges(&queue, 1));
    let building = recorded("building");
    assert_eq!(building.units.len(), 2);
    assert_eq!(poll(&building, &[]).next, judges(&building, 2));
}

/// An answer with a second page of branches or of entries, or a status state GitHub does not
/// document, is refused, never read as a shorter queue.
#[test]
fn a_partial_answer_or_an_unknown_state_is_refused() {
    let whole = answer("three");
    let more = "\"hasNextPage\": true";
    let branches = whole.replacen("\"hasNextPage\": false", more, 1);
    let entries = whole.replace(
        "{\"entries\": {\"pageInfo\": {\"hasNextPage\": false}",
        &format!("{{\"entries\": {{\"pageInfo\": {{{more}}}"),
    );
    let posted = answer("posted");
    let stale = posted.replace(
        "\"live\", \"state\": \"SUCCESS\"",
        "\"live\", \"state\": \"STALE\"",
    );
    for (text, from) in [(branches, &whole), (entries, &whole), (stale, &posted)] {
        assert_ne!(&text, from);
        assert!(Queue::parse(&text, |_| true).is_err(), "{text}");
    }
}

/// A head's own row stands whatever the stores were; a row of another head of its tree is
/// reused only at the stores it was judged at.
#[test]
fn a_heads_verdict_stands_when_the_stores_move() {
    let (head, other) = (oid('a', 1), oid('a', 9));
    let at = |stores: u64| Data::parse(&format!("{stores:040x}")).expect("a digest");
    let row = |commit: &Oid, outcome| {
        Line::Row(Row {
            outcome,
            commit: commit.clone(),
            at: Instant::parse("2026-11-30T00:00:00Z").expect("an instant"),
            beside: Beside::Data(at(1)),
        })
    };
    let own = [vec![row(&head, GREEN)]];
    assert_eq!(Judged::head(&own, &head, &at(2)), Reading::Agreed(GREEN));
    let reused = [vec![row(&other, RED)]];
    assert_eq!(Judged::head(&reused, &head, &at(1)), Reading::Agreed(RED));
    assert_eq!(Judged::head(&reused, &head, &at(2)), Reading::Unjudged);
}

/// A head that already holds the status the step would post gets none.
#[test]
fn a_status_already_posted_is_not_posted_again() {
    let queue = recorded("posted");
    assert_eq!(queue.units[2].head.posted, Posted::Done(GREEN));
    assert!(poll(&queue, &[(3, GREEN)]).posts.is_empty());
}

/// A simulated queue: entries with what the live half would say of each, merged and ejected as
/// GitHub does, a head's tree a function of the entries it holds, and stores whose digest moves
/// between polls and while a head is judged.
#[derive(Clone, Debug)]
struct Entry {
    pr: u32,
    says: Says,
    /// The table held a row for its head's tree before the first poll (an earlier gate's).
    kept: bool,
    /// Stacked on the entry before it.
    stacked: bool,
    admitted: bool,
}

/// What the live half says of a head once the entry is merged in.
#[derive(Clone, Copy, Debug)]
enum Says {
    Green,
    Red,
    /// Green, whatever was red ahead of it: a red does not always stay red behind it.
    Fixes,
    /// Red at stores of an odd digest: a verdict that depends on the stores.
    ByStores,
}

#[derive(Clone, Debug)]
enum Act {
    Poll,
    Enqueue(Entry),
    /// A person takes the unit at this place (modulo the queue's length) out.
    Dequeue(usize),
    /// The mail pass or the secretary wrote a store.
    StoresMove,
}

struct World {
    merged: Vec<Entry>,
    entries: Vec<Entry>,
    /// Bumped at every rebuild, so a rebuilt head is a new commit.
    builds: u64,
    stores: u64,
    statuses: BTreeMap<String, Outcome>,
    /// The verdict table's live lines, by tree.
    rows: BTreeMap<String, Vec<Line>>,
    /// Each head's entries, oldest first, for what the live half says of it.
    held: BTreeMap<String, Vec<Entry>>,
}

fn hashed(parts: &impl Hash) -> Oid {
    let mut h = DefaultHasher::new();
    parts.hash(&mut h);
    Oid::parse(&format!("{:040x}", h.finish())).expect("an oid")
}

fn digest(stores: u64) -> Data {
    Data::parse(&format!("{stores:040x}")).expect("a digest")
}

impl World {
    fn units(&self) -> Vec<Vec<Entry>> {
        let mut units: Vec<Vec<Entry>> = Vec::new();
        for entry in &self.entries {
            match units.last_mut() {
                Some(unit) if entry.stacked => unit.push(entry.clone()),
                Some(_) | None => units.push(vec![entry.clone()]),
            }
        }
        units
    }

    /// What the live half says of a head holding `entries` at the stores `stores`.
    fn says(entries: &[Entry], stores: u64) -> Outcome {
        let red = entries.iter().fold(false, |red, e| match e.says {
            Says::Green => red,
            Says::Red => true,
            Says::Fixes => false,
            Says::ByStores => red || stores % 2 == 1,
        });
        if red { Outcome::Red } else { Outcome::Green }
    }

    fn write(&mut self, tree: &Oid, commit: Oid, outcome: Outcome) {
        let row = Row {
            outcome,
            commit,
            at: Instant::parse("2026-11-30T00:00:00Z").expect("an instant"),
            beside: Beside::Data(digest(self.stores)),
        };
        self.rows
            .entry(tree.to_string())
            .or_default()
            .push(Line::Row(row));
    }

    fn queue(&mut self) -> Queue {
        let mut holds: Vec<Entry> = self.merged.clone();
        let mut units = Vec::new();
        for unit in self.units() {
            holds.extend(unit.iter().cloned());
            let held: Vec<u32> = holds.iter().map(|e| e.pr).collect();
            let mut sorted = held.clone();
            sorted.sort_unstable();
            let tree = hashed(&("tree", &sorted));
            let commit = hashed(&("commit", self.builds, &held));
            self.held.insert(commit.to_string(), holds.clone());
            if self.builds == 0
                && unit[unit.len() - 1].kept
                && !self.rows.contains_key(&tree.to_string())
            {
                let earlier = hashed(&("an earlier gate", &sorted));
                let outcome = World::says(&holds, self.stores);
                self.write(&tree, earlier, outcome);
            }
            let posted = self
                .statuses
                .get(&commit.to_string())
                .map_or(Posted::Nothing, |o| Posted::Done(*o));
            units.push(Unit {
                prs: unit.iter().map(|e| e.pr).collect(),
                head: Head {
                    branch: format!("pr-{}", unit[unit.len() - 1].pr),
                    commit,
                    tree,
                    posted,
                },
                admission: if unit.iter().all(|e| e.admitted) {
                    Admission::Admitted
                } else {
                    Admission::Unadmitted
                },
            });
        }
        Queue { units }
    }

    /// The table's reading of a head, by the box's own rule (`Judged::head`).
    fn reading(&self, head: &Head) -> Reading {
        let lines = self
            .rows
            .get(&head.tree.to_string())
            .cloned()
            .unwrap_or_default();
        Judged::head(&[lines], &head.commit, &digest(self.stores))
    }

    /// The live half of `head`: its row at the stores' digest read before the run, and the
    /// stores moved while it ran.
    fn judge(&mut self, head: &Head) {
        let outcome = World::says(&self.held[&head.commit.to_string()], self.stores);
        self.write(&head.tree, head.commit.clone(), outcome);
        self.stores += 1;
    }

    /// GitHub after a poll's statuses: a `success` merges its unit and every unit ahead; a
    /// `failure` on the front unit ejects it, and every unit behind is built again.
    fn react(&mut self, queue: &Queue) {
        let green = queue
            .units
            .iter()
            .rposition(|u| self.statuses.get(&u.head.commit.to_string()) == Some(&Outcome::Green));
        let mut units = self.units();
        if let Some(at) = green {
            for unit in units.drain(..=at) {
                assert!(
                    unit.iter().all(|e| e.admitted),
                    "an unadmitted entry merged"
                );
                self.merged.extend(unit);
            }
            self.builds += 1;
        } else if let Some(front) = queue.units.first()
            && self.statuses.get(&front.head.commit.to_string()) == Some(&Outcome::Red)
        {
            units.remove(0);
            self.builds += 1;
        }
        self.entries = units.into_iter().flatten().collect();
    }
}

fn entry() -> impl Strategy<Value = Entry> {
    (
        prop_oneof![
            12 => Just(Says::Green),
            5 => Just(Says::Red),
            2 => Just(Says::Fixes),
            2 => Just(Says::ByStores),
        ],
        prop::bool::weighted(0.2),
        prop::bool::weighted(0.25),
        prop::bool::weighted(0.9),
    )
        .prop_map(|(says, kept, stacked, admitted)| Entry {
            pr: 0,
            says,
            kept,
            stacked,
            admitted,
        })
}

fn act() -> impl Strategy<Value = Act> {
    prop_oneof![
        6 => Just(Act::Poll),
        1 => entry().prop_map(Act::Enqueue),
        1 => (0..12usize).prop_map(Act::Dequeue),
        2 => Just(Act::StoresMove),
    ]
}

/// A `success` rests on a green row of the live half: the head's own, or its tree's at these
/// stores.
fn passed(world: &World, head: &Head) -> bool {
    let now = Beside::Data(digest(world.stores));
    world.rows.get(&head.tree.to_string()).is_some_and(|lines| {
        lines.iter().any(|line| match line {
            Line::Row(row) => {
                row.outcome == Outcome::Green && (row.commit == head.commit || row.beside == now)
            }
            Line::SetAside(_) => false,
        })
    })
}

/// Checks one poll's laws, then does what the box does: posts, and judges what it names.
fn polled(world: &mut World, judged_once: &mut BTreeSet<String>) -> Result<Queue, TestCaseError> {
    let queue = world.queue();
    let poll = step(&queue, |head| world.reading(head));
    for Posting { head, state, .. } in &poll.posts {
        if *state == Outcome::Green {
            prop_assert!(
                passed(world, head),
                "success on {} with no green row",
                head.commit
            );
        }
        world.statuses.insert(head.commit.to_string(), *state);
    }
    let replayed = step(&world.queue(), |head| world.reading(head));
    prop_assert!(
        replayed.posts.is_empty(),
        "a replay posted {:?}",
        replayed.posts
    );
    prop_assert_eq!(&replayed.next, &poll.next);
    bisect_order(&queue, &poll.next, |head| world.reading(head))?;
    match poll.next {
        Next::Judge(head) => {
            let commit = head.commit.to_string();
            prop_assert!(
                judged_once.insert(commit.clone()),
                "{} judged twice",
                commit
            );
            world.judge(&head);
        }
        Next::Idle => {
            let open = queue
                .units
                .iter()
                .take_while(|u| u.admission == Admission::Admitted);
            if open
                .clone()
                .any(|u| world.reading(&u.head) == Reading::Agreed(Outcome::Red))
            {
                for unit in &queue.units {
                    prop_assert!(world.statuses.contains_key(&unit.head.commit.to_string()));
                }
            }
        }
    }
    Ok(queue)
}

/// On a red, the head judged is `bisect`'s midpoint between the deepest green before the least
/// red and that red, until they are neighbours.
fn bisect_order(
    queue: &Queue,
    next: &Next,
    reading: impl Fn(&Head) -> Reading,
) -> Result<(), TestCaseError> {
    let open: Vec<&Unit> = queue
        .units
        .iter()
        .take_while(|u| u.admission == Admission::Admitted)
        .collect();
    let Some(red) = open
        .iter()
        .position(|u| reading(&u.head) == Reading::Agreed(Outcome::Red))
    else {
        return Ok(());
    };
    let hi = red + 1;
    let lo = open[..red]
        .iter()
        .rposition(|u| reading(&u.head) == Reading::Agreed(Outcome::Green))
        .map_or(0, |at| at + 1);
    if hi - lo > 1
        && let Next::Judge(head) = next
    {
        prop_assert_eq!(head, &open[usize::midpoint(lo, hi) - 1].head);
    }
    Ok(())
}

fn run(entries: Vec<Entry>, acts: Vec<Act>) -> Result<(), TestCaseError> {
    let numbered = |(n, e): (usize, Entry)| Entry {
        pr: u32::try_from(n).expect("a few") + 1,
        ..e
    };
    let mut all: Vec<Entry> = entries.into_iter().enumerate().map(numbered).collect();
    let mut world = World {
        merged: Vec::new(),
        entries: all.clone(),
        builds: 0,
        stores: 0,
        statuses: BTreeMap::new(),
        rows: BTreeMap::new(),
        held: BTreeMap::new(),
    };
    let mut judged_once = BTreeSet::new();
    let polls = acts.into_iter().chain((0..200).map(|_| Act::Poll));
    for act in polls {
        match act {
            Act::Poll => {
                let queue = polled(&mut world, &mut judged_once)?;
                world.react(&queue);
            }
            Act::Enqueue(e) => {
                let e = numbered((all.len(), e));
                all.push(e.clone());
                world.entries.push(e);
            }
            Act::Dequeue(at) => {
                let mut units = world.units();
                if !units.is_empty() {
                    let at = at % units.len();
                    units.remove(at);
                    world.entries = units.into_iter().flatten().collect();
                    world.builds += 1;
                }
            }
            Act::StoresMove => world.stores += 1,
        }
    }
    prop_assert!(
        world.entries.is_empty(),
        "the queue never drained: {:?}",
        world.entries
    );
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// Over queues of 1 to 12 entries (greens, reds, entries that fix a red ahead, entries whose
    /// verdict depends on the stores, stacks, unadmitted entries and rows an earlier gate left),
    /// with entries arriving and leaving and the stores moving between polls and during every
    /// judging, at every poll: a `success` rests on a green row of the head or of its tree at
    /// these stores, no head is judged twice while it stands in the queue, a red is searched in
    /// `bisect`'s order with a status on every head once the step is idle, and a replayed poll
    /// posts nothing; and the queue drains with no unadmitted entry merged.
    #[test]
    fn the_poller_drains_the_queue_by_its_laws(
        entries in prop::collection::vec(entry(), 1..=12),
        acts in prop::collection::vec(act(), 0..24),
    ) {
        run(entries, acts)?;
    }
}
