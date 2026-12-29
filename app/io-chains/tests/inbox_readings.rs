//! Every proposal's reading, pinned, so a change to how the inbox is stored or folded shows here
//! first: `app/io-chains/tests/fixtures/inbox-proposals/` holds objects written once and never
//! regenerated.

use std::path::{Path, PathBuf};

use prodrome_data::event::{mk_sealed, seal_hash};
use prodrome_data::literal::Datetime;
use prodrome_data::policy::Untrusted;
use prodrome_term::fpl::mk_flat;
use prodrome_todo::event::mk_spec_revised;
use suzatary_base::chains::ChainName;
use suzatary_inbox::secretary::inbox::{Fold, Object};
use suzatary_inbox::secretary::stamp::stamp;
use suzatary_inbox::secretary::tapped::Tapped;
use suzatary_io_chains::objects::Objects;
use suzatary_signatures::chain_set::ChainSet;
use suzatary_signatures::chain_set::Read;
use suzatary_triage::rule::Rule as _;

/// The instant every reading is taken at: after every response in the frozen store, before the
/// live device code's expiry.
fn now() -> Datetime {
    Datetime::new(2026, 10, 1, 12, 0, 0, 0).expect("an instant")
}

fn store() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/inbox-proposals")
}

/// The chains the readings are priced through: `life`, whose `reply` (which one frozen proposal
/// serves) is priced 0.3, so that proposal reads its todo's 0.3.
fn life() -> Read {
    let root = mk_sealed(
        None,
        suzatary_record::record::stored(
            mk_spec_revised(
                "reply",
                Datetime::new(2026, 9, 27, 9, 0, 0, 0).expect("an instant"),
                "ada",
                mk_flat(0.3).expect("a flat"),
                "",
            )
            .expect("an event"),
        ),
    );
    Read::of_objects([(
        ChainName::new("life").expect("a slug"),
        Untrusted::none(),
        vec![(seal_hash(&root), root)],
    )])
}

fn printed(fold: &Fold) -> String {
    pinned(fold, &life().set(now()))
}

/// Every proposal of `fold` at the set's instant, three lines each, the frozen inbox's
/// `readings.txt`: when it was asked, its reading and what follows from it, its value priced
/// through the chains' `set`; every response; and what a tap would do. Then a line for each
/// proposal answered and never asked.
fn pinned(fold: &Fold, set: &ChainSet<'_>) -> String {
    let unasked = fold
        .unasked()
        .iter()
        .map(|id| format!("{id} answered and never asked\n"));
    fold.objects()
        .map(|object| pin(fold, object, set))
        .chain(unasked)
        .collect()
}

fn pin(fold: &Fold, object: &Object, set: &ChainSet<'_>) -> String {
    let responses: Vec<String> = object.responses.iter().map(ToString::to_string).collect();
    let tapped = Tapped { now: set.at() };
    let decide = match fold.one(&object.id) {
        Ok(one) if tapped.holds(one) => "perform".to_owned(),
        Ok(_) => "answer".to_owned(),
        Err(refused) => format!("refused: {}", refused.message()),
    };
    format!(
        "{id} at={at} reading={reading} open={open} performs={performs} tries={tries} \
         value={value:?}\n  responses=[{responses}]\n  decide={decide}\n",
        id = object.id,
        at = stamp(object.at),
        reading = object.reading,
        open = object.reading.open(),
        performs = object.reading.performs(),
        tries = object.tries(),
        value = suzatary_inbox::secretary::inbox::value(object, set),
        responses = responses.join(", "),
    )
}

/// `inbox-proposals` reads as `readings.txt` beside it.
#[test]
fn the_frozen_proposal_store_reads_as_pinned() {
    let dir = store();
    let store = Objects::open(&dir);
    let fold = suzatary_inbox::secretary::inbox::fold(&store).expect("the proposal store folds");
    let pinned = std::fs::read_to_string(dir.join("readings.txt")).expect("the pinned readings");
    assert_eq!(printed(&fold), pinned);
}
