//! `suzatary todos replay --moves`: each store's links checked against the levels it later held.
//! It prints counts and goal ids, never a row's text or a reason.

use std::num::NonZeroU32;

use prodrome_data::instant::instant_of;
use prodrome_data::literal::Datetime;
use prodrome_fpl::fpl;
use suzatary_plan::came_true::{CameTrue, Window};
use suzatary_plan::ledger::Ledger;
use suzatary_plan::tally::Tally;

use super::Listing;

/// The links of every store `read` holds (or of `only`), read as the stores stand at `until`.
pub(super) fn run(
    read: &Listing,
    only: Option<&str>,
    from: Datetime,
    until: Datetime,
    after: NonZeroU32,
) -> anyhow::Result<()> {
    let window = Window {
        from: instant_of(from),
        until: instant_of(until),
        after,
    };
    let set = read.read.set(until);
    println!(
        "links of todos done after {} and read {after} days later, up to {}",
        fpl::iso(window.from),
        fpl::iso(window.until)
    );
    for (chain, _) in &read.stores {
        if only.is_some_and(|name| chain.as_str() != name) {
            continue;
        }
        let held = set.held(chain)?;
        let ledger = Ledger::of(held.sides, window.from, window.until, held.untrusted)?;
        let came = CameTrue::of(&ledger, window);
        println!("{}", chain.as_str());
        if !came.situations.is_empty() {
            println!("  all: {}", counts(&came.overall()));
        }
        for (goal, tally) in &came.situations {
            println!("  {goal}: {}", counts(tally));
        }
    }
    Ok(())
}

fn counts(tally: &Tally) -> String {
    format!(
        "known {}, came true {}, unknown {}, share {}, gap {}",
        tally.known,
        tally.came_true,
        tally.unknown,
        tally
            .share()
            .map_or("-".to_owned(), |share| format!("{share:.2}")),
        tally
            .mean_gap()
            .map_or("-".to_owned(), |gap| format!("{gap:+.2}")),
    )
}
