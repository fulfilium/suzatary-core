//! The upkeep chain's rows of the mistakes of ours that stopped a card: one row for each reason,
//! open while a card stands stopped by it.

use std::collections::BTreeMap;

use suzatary_base::reference::TodoRef;
use suzatary_base::refusal::Refusal;
use suzatary_connect::deployment::Deployment;
use suzatary_inbox::secretary::inbox::Fold;
use suzatary_inbox::secretary::responded::{Responded, Tried};

use crate::secretary::conditions::{Family, Reading, Verdict};
use crate::secretary::keep::{Evidence, OnClosed, keep};
use crate::secretary::{Bound, upkeep};

fn family() -> Family {
    Family::named("cardfault")
}

fn row(reason: &str) -> (String, Verdict<Evidence>) {
    let detail = format!("The owner said yes to a card and the box could not do it: {reason}");
    let evidence = Evidence::plain("Mend what stopped a card after its yes", &detail, None);
    (family().id(reason), Verdict::Broken(evidence))
}

/// Open the row of `reason` and name it; `None` where the deployment names no upkeep chain.
pub fn note(
    chains: &[Bound<'_>],
    deployment: &Deployment,
    reason: &str,
) -> Result<Option<TodoRef>, Refusal> {
    let Some(bound) = upkeep(chains, deployment)? else {
        return Ok(None);
    };
    let (todo, broken) = row(reason);
    let reading = Reading {
        said: BTreeMap::from([(todo.clone(), broken)]),
        ..Reading::default()
    };
    keep(chains, deployment, &reading, OnClosed::Reopens)?;
    format!("todo:{}/{todo}", bound.name)
        .parse()
        .map(Some)
        .map_err(|failed| Refusal::internal(format!("the row's name: {failed}")))
}

/// The rows as the inbox has them: a reason no card stands stopped by is over.
#[must_use]
pub fn reading(inbox: &Fold) -> Reading<Evidence> {
    let said = inbox
        .objects()
        .filter_map(|object| {
            let Responded::Tried {
                tried: Tried::Fault { reason, .. },
                ..
            } = &object.reading.shown()?.response
            else {
                return None;
            };
            Some(row(reason))
        })
        .collect();
    Reading {
        read: "No card stands stopped by it: each was done, answered, or asks again.".to_owned(),
        said,
        cleared: vec![family()],
    }
}
