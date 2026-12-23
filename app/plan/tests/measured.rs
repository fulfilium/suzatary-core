//! A run writes the level of its reading under the anchors of the reason in force, and writes a
//! reason that keeps those anchors, so the next run reads the same rule. A pull request's own
//! commits are those its branch added, and the readings of runs do not depend on their order.

use std::collections::BTreeSet;

use proptest::prelude::*;
use suzatary_base::repo_ids::RepoName;
use suzatary_plan::measured::{
    Anchors, Commit, Commits, Event, Merge, Outcome, Reading, Run, Source, Window, calibrate,
    gates_within_20m, green_nights, merged_per_day, own_commits, reds_from_change, written,
};

fn source() -> impl Strategy<Value = Source> {
    let repository: RepoName = "example/lib".parse().expect("a repository name");
    let workflow = || "gate.yml".to_owned();
    prop_oneof![
        Just(Source::MergedPerDay {
            repository: repository.clone()
        }),
        Just(Source::GreenNights {
            repository,
            workflow: workflow()
        }),
        Just(Source::MovesComeTrue {}),
    ]
}

proptest! {
    #[test]
    fn a_run_writes_the_calibrated_level_and_keeps_the_anchors(
        r1 in -1.0e6..1.0e6f64,
        r9 in -1.0e6..1.0e6f64,
        reading in -1.0e6..1.0e6f64,
        days in 1u32..400,
        source in source(),
        before in "[a-z ,.]{0,30}",
    ) {
        prop_assume!(Anchors::new(r1, r9).is_ok());
        let anchors = Anchors::new(r1, r9).expect("two different numbers");
        let in_force = format!("{before} {anchors}");
        let reading = Reading::new(reading).expect("finite");
        let wrote = written(reading, days, &source, &in_force).expect("anchors in the reason");
        prop_assert_eq!(wrote.level.to_bits(), calibrate(reading, &anchors).to_bits());
        prop_assert!((0.0..=1.0).contains(&wrote.level));
        prop_assert_eq!(Anchors::in_reason(&wrote.reason), Ok(anchors));
    }
}

/// One thing that happens to a repository. A branch is named by any number, taken modulo the
/// branches there are.
#[derive(Debug, Clone, Copy)]
enum Op {
    Push,
    Open,
    Stack(usize),
    Commit(usize),
    Sync(usize),
    Land(usize),
}

fn op() -> impl Strategy<Value = Op> {
    prop_oneof![
        Just(Op::Push),
        Just(Op::Open),
        any::<usize>().prop_map(Op::Stack),
        any::<usize>().prop_map(Op::Commit),
        any::<usize>().prop_map(Op::Sync),
        any::<usize>().prop_map(Op::Land),
    ]
}

/// A branch: its head, and the times of the commits made on it or on the branch it started from.
#[derive(Clone)]
struct Branch {
    head: i64,
    made: BTreeSet<i64>,
}

/// The commits after `ops`, and each merge with the commits its branch added. A commit's time is
/// its number, so no two commits share one and no commit is older than its parents.
#[derive(Default)]
struct History {
    commits: Commits,
    merges: Vec<(i64, BTreeSet<i64>)>,
}

fn sha(at: i64) -> String {
    format!("c{at}")
}

impl History {
    fn add(&mut self, parents: &[i64]) -> i64 {
        let at = i64::try_from(self.commits.len()).expect("a short history");
        let parents = parents.iter().copied().map(sha).collect();
        self.commits.insert(sha(at), Commit { parents, at });
        at
    }

    fn of(ops: &[Op]) -> History {
        let mut history = History::default();
        let mut master = history.add(&[]);
        let mut landed = BTreeSet::from([master]);
        let mut branches: Vec<Branch> = Vec::new();
        for op in ops {
            let open = branches.len().max(1);
            match *op {
                Op::Push => {
                    master = history.add(&[master]);
                    landed.insert(master);
                }
                Op::Open => branches.push(Branch {
                    head: master,
                    made: BTreeSet::new(),
                }),
                Op::Stack(from) => {
                    if let Some(branch) = branches.get(from % open).cloned() {
                        branches.push(branch);
                    }
                }
                Op::Commit(on) => {
                    if let Some(branch) = branches.get_mut(on % open) {
                        branch.head = history.add(&[branch.head]);
                        branch.made.insert(branch.head);
                    }
                }
                Op::Sync(on) => {
                    if let Some(branch) = branches.get_mut(on % open) {
                        branch.head = history.add(&[branch.head, master]);
                        branch.made.insert(branch.head);
                    }
                }
                Op::Land(on) => {
                    if let Some(branch) = branches.get(on % open) {
                        let added = branch.made.difference(&landed).copied().collect();
                        master = history.add(&[master, branch.head]);
                        landed.extend(&branch.made);
                        landed.insert(master);
                        history.merges.push((master, added));
                    }
                }
            }
        }
        history
    }
}

fn run() -> impl Strategy<Value = Run> {
    let event = prop_oneof![
        Just(Event::PullRequest),
        Just(Event::Schedule),
        Just(Event::Other)
    ];
    let outcome = prop_oneof![
        (0..4000i64, 1u32..3).prop_map(|(ended, attempts)| Outcome::Green { ended, attempts }),
        Just(Outcome::Red),
        Just(Outcome::Unfinished),
    ];
    ("[abc]", 0..10 * DAY, event, outcome).prop_map(|(sha, at, event, outcome)| Run {
        sha,
        at,
        event,
        outcome: match outcome {
            Outcome::Green { ended, attempts } => Outcome::Green {
                ended: at + ended,
                attempts,
            },
            other @ (Outcome::Red | Outcome::Unfinished) => other,
        },
    })
}

fn run_readings(runs: &[Run], window: Window) -> impl PartialEq + std::fmt::Debug + use<> {
    (
        gates_within_20m(runs, window),
        green_nights(runs, window),
        reds_from_change(runs, window),
    )
}

const DAY: i64 = 86_400;

proptest! {
    #[test]
    fn a_merge_owns_the_commits_its_branch_added_that_the_listing_holds(
        ops in prop::collection::vec(op(), 0..40),
        since in 0..30i64,
    ) {
        let History { commits, merges } = History::of(&ops);
        let listed: Commits = (commits.into_iter())
            .filter(|(_, commit)| commit.at >= since)
            .collect();
        for (merge, added) in merges {
            let own: Option<BTreeSet<i64>> = own_commits(&listed, &sha(merge))
                .map(|own| own.iter().map(|commit| commit.at).collect());
            let held: BTreeSet<i64> = added.range(since..).copied().collect();
            let expected = (merge >= since && !held.is_empty()).then_some(held);
            prop_assert_eq!(own, expected);
        }
    }

    #[test]
    fn neither_the_order_of_a_listing_nor_a_run_outside_the_window_changes_a_reading(
        (runs, shuffled) in prop::collection::vec(run(), 0..20)
            .prop_flat_map(|runs| (Just(runs.clone()), Just(runs).prop_shuffle())),
        outside in prop::collection::vec(run(), 0..10),
    ) {
        let window = Window { end: 8 * DAY, days: 5 };
        let read = run_readings(&runs, window);
        prop_assert_eq!(&run_readings(&shuffled, window), &read);
        let mut more = shuffled;
        more.extend(outside.into_iter().map(|mut run| {
            run.at = if run.at % 2 == 0 {
                window.end + 1 + run.at
            } else {
                3 * DAY - run.at / 4
            };
            run
        }));
        prop_assert_eq!(&run_readings(&more, window), &read);
    }
}

#[test]
fn a_window_holds_its_end_and_not_its_start() {
    let window = Window {
        end: 10 * DAY,
        days: 2,
    };
    for (at, held) in [
        (window.end + 1, 0.0),
        (window.end, 1.0),
        (8 * DAY + 1, 1.0),
        (8 * DAY, 0.0),
    ] {
        let merge = Merge {
            number: 1,
            at,
            commit: sha(1),
        };
        let read = merged_per_day(&[merge], window);
        assert_eq!(read.value().to_bits(), (held / 2.0_f64).to_bits(), "{at}");
    }
}
