//! What each todo's own words were over time: the one reading of when they last changed, and of
//! when a day first stood in them.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use prodrome_data::event::TodoId;
use prodrome_data::instant::instant_of;
use prodrome_data::policy::Untrusted;
use suzatary_base::capability::Datetime;
use suzatary_base::zone::Zone;
use suzatary_record::record::TodoEvent;

/// The wordings of one todo, `body` and `detail` together.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Worded {
    /// Each wording with the day it was written, oldest first. No two neighbours are equal.
    pub wordings: Vec<(NaiveDate, String)>,
    /// When a trusted hand last changed the words.
    pub said: Option<Datetime>,
}

/// The wordings of every todo in `events`, which are in causal order. A write that leaves the
/// words as they were is no wording, and an untrusted one replaces no words of a trusted hand.
pub(crate) fn worded(
    events: &[TodoEvent],
    untrusted: &Untrusted,
    zone: Zone,
) -> BTreeMap<TodoId, Worded> {
    let mut all: BTreeMap<TodoId, Worded> = BTreeMap::new();
    for event in events {
        let TodoEvent::Authored(record) = event else {
            continue;
        };
        let words = format!(
            "{}\n{}",
            record.payload.body.as_str(),
            record.payload.detail.as_str()
        );
        let one = all.entry(event.todo().clone()).or_default();
        let trusted = !untrusted.actors().contains(event.actor());
        if one.wordings.last().is_some_and(|(_, last)| *last == words)
            || (!trusted && one.said.is_some())
        {
            continue;
        }
        one.wordings.push((zone.day(instant_of(event.at())), words));
        if trusted {
            one.said = Some(event.at());
        }
    }
    all
}
