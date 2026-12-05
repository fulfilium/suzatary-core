//! The skeleton replica as a device keeps it: a snapshot and each frame read back what was held,
//! and a copy of another form is another build's, never misread.

use serde::{Deserialize, Serialize};
use suzatary_skeleton::node::Parts;
use suzatary_skeleton::replica::{Answer, Header, Skeleton, frame, unframe};
use suzatary_skeleton::wire::{Frontier, Heads, SinceRead};
use suzatary_store::snapshot::{self, NotASnapshot};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "node")]
enum Seen {
    Genesis,
    Event { of: u8 },
}

impl Header for Seen {
    fn genesis(&self) -> bool {
        matches!(self, Seen::Genesis)
    }
}

fn name(n: u8) -> String {
    format!("{n:02x}").repeat(32)
}

fn node(n: u8, parents: &[u8], header: Seen) -> Parts<Seen> {
    Parts {
        hash: name(n),
        parents: parents.iter().map(|p| name(*p)).collect(),
        size: usize::from(n) * 10,
        header,
    }
}

/// A genesis and two events, one resting on the other.
fn answer() -> Answer<Seen> {
    Answer {
        heads: Heads::These {
            heads: vec![name(3)],
        },
        geneses: vec![name(1)],
        epoch: 7,
        nodes: vec![
            node(1, &[], Seen::Genesis),
            node(2, &[1], Seen::Event { of: 2 }),
            node(3, &[2], Seen::Event { of: 3 }),
        ],
        since: SinceRead::Unknown,
        frontier: Frontier {
            digest: "a".repeat(64),
            count: 3,
        },
    }
}

#[test]
fn a_snapshot_and_the_frames_of_each_move_read_back_what_the_replica_held() {
    let mut held = Skeleton::default();
    let mut frames = Vec::new();
    let piece = held.piece(answer(), 5).expect("an answer");
    frames.push(frame(&piece).expect("a frame"));
    frames.push(frame(&held.land()).expect("a frame"));

    let mut replayed = Skeleton::default();
    for bytes in &frames {
        replayed.apply(&unframe(bytes).expect("a frame of this form"));
    }
    assert_eq!(replayed, held, "the frames rebuild the replica");

    let printed = snapshot::snapshot(&held).expect("a snapshot");
    let read: Skeleton<Seen> = snapshot::from_snapshot(&printed).expect("a snapshot of this form");
    assert_eq!(read, held, "the snapshot reads back");
    assert_eq!(
        read.landed()
            .iter()
            .map(|n| n.header().clone())
            .collect::<Vec<_>>()
            .len(),
        3
    );
}

#[test]
fn a_copy_of_the_form_before_the_skeleton_is_another_builds() {
    // Form 2 is the whole objects of the stores that are not pulled as a skeleton.
    let earlier = [2_u32.to_le_bytes().as_slice(), b"whole objects"].concat();
    assert!(matches!(
        snapshot::from_snapshot::<Skeleton<Seen>>(&earlier),
        Err(NotASnapshot::Form { found: 2, reads: 3 })
    ));
    assert!(matches!(
        unframe::<Seen>(&earlier),
        Err(NotASnapshot::Form { found: 2, reads: 3 })
    ));
}
