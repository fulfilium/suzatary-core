//! What a device keeps of the lines' content (`Outlines::plan`) is a function of the nodes held,
//! whatever order and batches they arrived in (its budget law is `web/test/lazylines.test.ts`'s).

use proptest::prelude::*;
use suzatary_lines::secretary::held_replica::Quota;
use suzatary_lines::secretary::outlines::{Outlines, Parsed};
use suzatary_lines::secretary::step::Step;
use suzatary_lines::wire::lines::{LineWriter, NodeHeader, SkeletonNode};

const CONVERSATIONS: [&str; 3] = ["a", "b", "c"];

fn name(n: usize) -> String {
    format!("{n:064x}")
}

fn genesis() -> String {
    "f".repeat(64)
}

/// Line `n`: of a conversation, at an hour, of a size, resting on the genesis.
#[derive(Debug, Clone)]
struct Line {
    of: &'static str,
    hour: u8,
    size: usize,
}

fn parsed(n: usize, line: &Line) -> Parsed {
    Parsed::of(SkeletonNode {
        hash: name(n),
        parents: vec![genesis()],
        size: line.size,
        header: NodeHeader::Line {
            conversation: line.of.to_owned(),
            at: format!("2026-11-17T{:02}:00:00", line.hour),
            kind: "Said".to_owned(),
            keys: Vec::new(),
            step: Step::Asks,
            writer: LineWriter::Other,
        },
    })
    .expect("a node")
}

fn genesis_node() -> Parsed {
    Parsed::of(SkeletonNode {
        hash: genesis(),
        parents: Vec::new(),
        size: 1,
        header: NodeHeader::Structure {
            kind: "Genesis".to_owned(),
        },
    })
    .expect("a node")
}

fn lines() -> impl Strategy<Value = Vec<Line>> {
    proptest::collection::vec(
        (
            prop::sample::select(CONVERSATIONS.to_vec()),
            0..4u8,
            1..40usize,
        )
            .prop_map(|(of, hour, size)| Line { of, hour, size }),
        0..10,
    )
}

/// Every node, the genesis last, held in batches cut where `cuts` says, in the order `order`.
fn held(lines: &[Line], order: &[prop::sample::Index], cuts: &[bool]) -> Outlines {
    let mut all: Vec<Parsed> = lines
        .iter()
        .enumerate()
        .map(|(n, l)| parsed(n, l))
        .collect();
    all.push(genesis_node());
    let mut shuffled = Vec::new();
    for index in order {
        if all.is_empty() {
            break;
        }
        shuffled.push(all.remove(index.index(all.len())));
    }
    shuffled.append(&mut all);
    let mut outlines = Outlines::default();
    let mut batch = Vec::new();
    for (i, node) in shuffled.into_iter().enumerate() {
        batch.push(node);
        if cuts.get(i).copied().unwrap_or(false) {
            outlines.hold(std::mem::take(&mut batch), &[]);
        }
    }
    outlines.hold(batch, &[]);
    outlines
}

fn plan(outlines: &Outlines, budget: usize) -> Vec<String> {
    outlines
        .plan(budget)
        .into_iter()
        .map(|h| h.as_str().to_owned())
        .collect()
}

proptest! {
    /// Two tabs that hold the same nodes keep the same content, newest conversation first,
    /// however the box handed the nodes over.
    #[test]
    fn the_plan_is_a_function_of_the_nodes_held(
        lines in lines(),
        a in proptest::collection::vec(any::<prop::sample::Index>(), 11),
        b in proptest::collection::vec(any::<prop::sample::Index>(), 11),
        cuts_a in proptest::collection::vec(any::<bool>(), 11),
        cuts_b in proptest::collection::vec(any::<bool>(), 11),
        budget in 0..200usize,
    ) {
        let (x, y) = (held(&lines, &a, &cuts_a), held(&lines, &b, &cuts_b));
        prop_assert_eq!(plan(&x, budget), plan(&y, budget));
    }
}

/// A browser that says no quota keeps 64 MiB, and one that says keeps a tenth of it, at most
/// 256 MiB.
#[test]
fn the_budget_is_a_tenth_of_the_quota_within_its_bounds() {
    assert_eq!(Quota::Unknown.budget(), 64 * 1024 * 1024);
    assert_eq!(Quota::Known(1000).budget(), 100);
    assert_eq!(Quota::Known(u64::MAX).budget(), Quota::MOST);
}
