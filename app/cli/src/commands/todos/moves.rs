//! `suzatary todos replay --moves`: each store's moves checked against the levels it later held.
//! It prints counts and situation ids, never a row's text or a reason.

use std::num::NonZeroU32;

use prodrome_data::instant::instant_of;
use prodrome_data::literal::Datetime;
use prodrome_fpl::fpl;
use suzatary_plan::came_true::{CameTrue, Window};
use suzatary_plan::ledger::Ledger;
use suzatary_plan::tally::Tally;

use super::Listing;

/// The moves of every store `read` holds (or of `only`), read as the stores stand at `until`.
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
        "moves of actions closed after {} and read {after} days later, up to {}",
        fpl::iso(window.from),
        fpl::iso(window.until)
    );
    for (chain, _) in &read.stores {
        if only.is_some_and(|name| chain.as_str() != name) {
            continue;
        }
        let held = set.held(chain)?;
        let came = CameTrue::of(
            &Ledger::of(&held.sides.0, window.until, held.untrusted),
            window,
        );
        println!("{}", chain.as_str());
        let all = came.overall();
        print_moved("all", &all.gains, &all.costs);
        for (situation, moved) in &came.situations {
            print_moved(situation.as_str(), &moved.gains, &moved.costs);
        }
    }
    Ok(())
}

fn print_moved(name: &str, gains: &Tally, costs: &Tally) {
    for (word, tally) in [("gains", gains), ("costs", costs)] {
        if tally.known + tally.unknown > 0 {
            println!("  {name} {word}: {}", counts(tally));
        }
    }
}

fn counts(tally: &Tally) -> String {
    let number = |value: Option<f64>, sign: &str| {
        value.map_or("-".to_owned(), |value| match sign {
            "+" => format!("{value:+.2}"),
            _ => format!("{value:.2}"),
        })
    };
    format!(
        "known {}, came true {}, unknown {}, share {}, gap {}, weighted gap {}, brier {}, base {}",
        tally.known,
        tally.came_true,
        tally.unknown,
        number(tally.share(), ""),
        number(tally.mean_gap(), "+"),
        number(tally.weighted_gap(), "+"),
        number(tally.brier(), ""),
        number(tally.share().map(|share| share * (1.0 - share)), ""),
    )
}
