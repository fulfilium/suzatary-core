//! The gaps of each store: where its objective needs actions that nobody wrote down. A gap is a
//! situation with a high pull and a low cover (Prodrome SPEC §7.6). It is a reading of its own.
//! It is never a row of [`crate::listed`] and never has a price, so it never sorts against an
//! action: a person reads it as a prompt to write actions that move the situation, and the gap
//! ends when its cover rises.

use std::cmp::Ordering;

use prodrome_data::event::TodoId;
use prodrome_reading::groups::{Step, located};
use suzatary_base::chains::ChainName;
use suzatary_record::decoration::records_of;
use suzatary_signatures::chain_set::{ChainSet, NotAMember};

use crate::priced::Rows;

/// One situation of a store's objective: how much its level is worth (`pull`, above 1 where a
/// rise of the level raises the plan's value) and how much of the rise the open actions claim
/// (`cover`, in `[0, 1]`). Only the name of the situation, never its words.
#[derive(Debug, Clone, PartialEq)]
pub struct Gapped {
    pub chain: ChainName,
    pub situation: TodoId,
    pub pull: f64,
    pub cover: f64,
}

/// The gaps of each of `chains` under its own root, at the rise [`Step::DEFAULT`], the largest
/// pull first and, at one pull, the lowest cover first. A chain that does not read is in the
/// second part.
#[must_use]
pub fn gapped(set: &ChainSet<'_>, chains: &[&ChainName]) -> (Vec<Gapped>, Vec<NotAMember>) {
    let mut rows = Vec::new();
    let mut failed = Vec::new();
    for chain in chains {
        match read(set, chain) {
            Ok(mut gaps) => rows.append(&mut gaps),
            Err(why) => failed.push(why),
        }
    }
    rows.sort_by(by_pull);
    (rows, failed)
}

fn read(set: &ChainSet<'_>, chain: &ChainName) -> Result<Vec<Gapped>, NotAMember> {
    let held = set.held(chain)?;
    let entries = set.entries(chain)?;
    let Some(env) = set.env(chain)? else {
        return Ok(Vec::new());
    };
    let records = records_of(&held.sides.0);
    let situations = entries
        .iter()
        .filter(|entry| {
            let written = entry.content().first().and_then(|name| records.get(name));
            written.is_some_and(|record| record.payload.is_situation())
        })
        .map(located);
    Ok(Rows::new(&entries, &env)
        .own_gaps(situations, set.instant(), Step::DEFAULT)
        .into_iter()
        .flatten()
        .map(|((_, situation), gap)| Gapped {
            chain: chain.clone(),
            situation,
            pull: gap.pull,
            cover: gap.cover,
        })
        .collect())
}

fn by_pull(left: &Gapped, right: &Gapped) -> Ordering {
    right
        .pull
        .total_cmp(&left.pull)
        .then(left.cover.total_cmp(&right.cover))
        .then_with(|| left.chain.cmp(&right.chain))
        .then_with(|| left.situation.cmp(&right.situation))
}
