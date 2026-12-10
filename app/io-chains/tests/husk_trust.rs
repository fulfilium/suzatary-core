//! A signature vouches for a husk and proves none (the Prodrome's law 77), held over the lines'
//! store: letting a line's words go moves no reading of trust but that line's own standing, and
//! no signature is made over a name whose whole is no longer here.

use std::collections::BTreeSet;
use std::path::Path;

use prodrome_dag::sign::{Registrar, Secret};
use prodrome_data::event::{Actor, Envelope, Hash, canonical_envelope, seal_hash};
use prodrome_data::policy::Untrusted;
use prodrome_data::schema::Schema as _;
use prodrome_data::sign::KeyAdded;
use suzatary_lines::secretary::line_event::LineEvent;
use suzatary_signatures::signatures::{
    BoxKeys, Provenance, Signers, Trust, UnsignedWrite, sign_unsigned,
};
use suzatary_store::store::{Prodrome as _, Reads as _};

use crate::stores::{Lines, lines_at, two_handles};

fn key() -> Secret {
    Secret::new(&"1".repeat(64)).expect("a seed")
}

/// Lines written through the store, their actor's `key` registered in the lines' genesis and
/// every line signed whole: the names of the lines, and the actor that wrote them.
fn signed_lines(writer: &Lines) -> (BTreeSet<Hash>, Actor) {
    let graph = writer.graph().expect("reads");
    let dag = graph.dag();
    let (genesis, _) = dag
        .objects()
        .iter()
        .find(|(_, object)| matches!(object, Envelope::Genesis(_)))
        .expect("a genesis");
    let lines: Vec<(Hash, Actor)> = dag
        .objects()
        .iter()
        .filter_map(|(name, object)| Some((*name, object.event()?.actor().clone())))
        .collect();
    let actor = lines.first().expect("a line").1.clone();
    let registered: Envelope<LineEvent> = Envelope::KeyAdded(KeyAdded {
        genesis: *genesis,
        actor: actor.clone(),
        key: key().public(),
    });
    let signatures = lines.iter().map(|(name, _)| {
        let signature: Envelope<LineEvent> = Envelope::Signed(key().sign(name));
        (seal_hash(&signature), canonical_envelope(&signature))
    });
    let prints: Vec<(Hash, String)> =
        std::iter::once((seal_hash(&registered), canonical_envelope(&registered)))
            .chain(signatures)
            .collect();
    writer.accept(&prints).expect("registered and signed");
    (lines.into_iter().map(|(name, _)| name).collect(), actor)
}

fn written(dir: &Path) -> (&'static Lines, BTreeSet<Hash>, Actor) {
    let (_, writer, push) = two_handles(dir);
    (1..5).for_each(push);
    let (lines, actor) = signed_lines(writer);
    (writer, lines, actor)
}

/// What a handle opened now reads: a husk keeps every name, so a handle that read before it
/// serves the whole until its next append, as `Objects::with` says.
fn fresh(dir: &Path) -> Lines {
    lines_at(dir).0
}

fn trust_of(store: &Lines) -> Trust {
    Trust::of(store.graph().expect("reads").dag(), &Registrar::Anyone)
}

/// LAW: a husk changes what trust says of its own line and of nothing else. Over the lines of a
/// store signed whole, then let go of their words, each line that became a husk reads as vouched
/// for by the key that proves it whole, and every other answer is what it was: each other
/// line's provenance, the findings (`why`, `unsigned`), the keys, the epochs, the home.
#[test]
fn letting_a_signed_line_go_moves_only_its_own_standing() {
    let dir = suzatary_testkit::scratch("husk-trust");
    let (writer, lines, _) = written(dir.path());
    let before = trust_of(writer);
    assert!(lines.iter().all(|line| before.proves(line)), "signed whole");

    assert!(writer.husk(&lines).expect("husked").objects > 0);
    let reread = fresh(dir.path());
    let husks = reread.graph().expect("reads").dag().husks().clone();
    assert!(!husks.is_empty(), "a line was let go");
    let after = trust_of(&reread);

    for line in &lines {
        let was = before.provenance(line).expect("a line");
        let reads = after.provenance(line).expect("a line");
        if husks.contains(line) {
            let Provenance::Proven { key } = was else {
                panic!("proven whole: {was:?}");
            };
            assert_eq!(reads, Provenance::Vouched { key });
            assert!(!after.proves(line), "a signature proves no husk");
        } else {
            assert_eq!(reads, was, "a whole line reads as it did");
        }
        assert_eq!(after.why(line), before.why(line), "no finding moves");
    }
    assert_eq!(
        after.unsigned().collect::<Vec<_>>(),
        before.unsigned().collect::<Vec<_>>()
    );
    assert_eq!(
        after.keys().collect::<Vec<_>>(),
        before.keys().collect::<Vec<_>>()
    );
    assert_eq!(after.epochs(), before.epochs());
    assert_eq!(after.predating(), before.predating());
    assert_eq!(after.home(), before.home());
}

/// LAW: a signature is offered no husk. `sign_unsigned` signs a line held whole and refuses the
/// same line once it is held as its husk, since the husk's name would prove a whole its signer
/// never hashed; nothing is signed by the refused call.
#[test]
fn no_signature_is_made_over_a_husk() {
    let dir = suzatary_testkit::scratch("husk-trust");
    let (writer, lines, actor) = written(dir.path());
    let line = *lines.iter().next().expect("a line");
    let at = prodrome_data::literal::Datetime::new(2026, 11, 15, 10, 0, 0, 0).expect("an instant");
    let write = [UnsignedWrite {
        name: line,
        actor,
        at,
    }];
    let keys = BoxKeys::of(
        &key().public(),
        &suzatary_base::capability::Secret::new("1".repeat(64)),
        &suzatary_base::capability::Secret::new("8".repeat(64)),
    )
    .expect("the keys");
    let signers = Signers::Held(keys);
    let untrusted = Untrusted::none();
    let signed = sign_unsigned(writer, &signers, &untrusted, &write).expect("a whole line signs");
    assert_eq!(signed.len(), 1, "a whole line is signed");

    writer.husk(&lines).expect("husked");
    let reread = fresh(dir.path());
    assert!(
        reread.graph().expect("reads").dag().husks().contains(&line),
        "the line is a husk"
    );
    let held = reread.objects().expect("reads").len();
    let refused = sign_unsigned(&reread, &signers, &untrusted, &write).expect_err("a husk");
    assert!(refused.to_string().contains("husk"), "{refused}");
    assert_eq!(
        reread.objects().expect("reads").len(),
        held,
        "nothing signed"
    );
}
