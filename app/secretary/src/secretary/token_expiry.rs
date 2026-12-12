//! A token that expires is a todo on the upkeep chain (`[upkeep]`), due on its expiry day. Its id
//! names the token and the day, so rereading an expiry adds nothing; a later expiry completes the
//! earlier todo.

use prodrome_data::event::Hash;
use suzatary_signatures::believed::ChainSides as _;

use suzatary_base::capability::Datetime;
use suzatary_base::refusal::Refusal;
use suzatary_connect::deployment::Deployment;
use suzatary_connect::settings::{Help, Settable};
use suzatary_health::health::Instant;
use suzatary_inbox::secretary::changes;
use suzatary_inbox::secretary::changes::{Act, Changeset, Provenance};
use suzatary_record::todo::{Deadline, Price, TodoFields};

#[must_use]
pub fn todo(name: &Settable, day: chrono::NaiveDate) -> String {
    format!("{}{}", prefix(name), day.format("%Y%m%d"))
}

fn prefix(name: &Settable) -> String {
    format!("token{}", name.handle())
}

/// The acts that bring `sides` up to `expiring`. `settings` is the Settings page's address.
pub fn acts(
    sides: &suzatary_record::record::Sides,
    at: Datetime,
    untrusted: &prodrome_data::policy::Untrusted,
    expiring: &[(Settable, Instant)],
    (settings, category): (&str, &str),
) -> Result<Vec<Act>, Refusal> {
    let open = suzatary_todo::todos::open_todos(sides, at, untrusted)?;
    let mut acts = Vec::new();
    for (name, expires) in expiring {
        let day = expires.date();
        let id = todo(name, day);
        let label = Help::label(name.name(), suzatary_services::plugin::Release::none());
        acts.extend(
            open.iter()
                .filter(|todo| {
                    todo.id.as_str().starts_with(&prefix(name)) && todo.id.as_str() < id.as_str()
                })
                .map(|todo| Act::Complete {
                    todo: todo.id.as_str().to_owned(),
                    note: format!("GitHub now says {label} expires on {day}, so it was replaced."),
                }),
        );
        if suzatary_todo::todos::current(&sides.0, at, &id).is_some() {
            continue;
        }
        acts.push(Act::Add {
            todo: id,
            fields: TodoFields {
                body: format!("Replace {label} before it expires on {day}"),
                rationale: "A lapsed token stops the secretary reaching the repositories until it \
                            is replaced, a small cost it recovers from, so it floors at 70%."
                    .to_owned(),
                kind: "todo".to_owned(),
                category: category.to_owned(),
                price: Price::Deadline(Deadline {
                    end_date: day,
                    start_percent: 85,
                    end_percent: 70,
                    lead_up: Some(chrono::Duration::weeks(2)),
                    start_date: None,
                }),
                detail: format!(
                    "GitHub says {label} expires on {day}. It fills the secret `{}`. Make a new \
                     token on GitHub, then #link(\"{settings}\")[replace it in Settings]. The box \
                     completes this todo once GitHub names a later expiry.",
                    name.name()
                ),
                waiting_on: String::new(),
            },
            from: Provenance::default(),
        });
    }
    Ok(acts)
}

/// Write [`acts`] to the upkeep chain as the secretary; a deployment with no `[upkeep]` writes
/// nothing.
pub fn write(
    chains: &[crate::secretary::Bound<'_>],
    deployment: &Deployment,
    expiring: &[(Settable, Instant)],
) -> Result<Vec<Hash>, Refusal> {
    let Some(bound) = crate::secretary::upkeep(chains, deployment)? else {
        return Ok(Vec::new());
    };
    let (caps, policy) = (&bound.caps, bound.policy);
    let at = caps.clock.now();
    let sides = caps.chain.sides()?;
    let settings = format!("{}/#/settings", deployment.app_url.trim_end_matches('/'));
    // The least important category.
    let category = deployment
        .categories
        .iter()
        .max_by_key(|(_, rank)| **rank)
        .map_or("", |(name, _)| name.as_str());
    let acts = acts(
        &sides,
        at,
        &policy.untrusted,
        expiring,
        (&settings, category),
    )?;
    let Ok(changeset) = Changeset::new(policy.name.as_str(), acts) else {
        return Ok(Vec::new());
    };
    let known: Vec<&str> = deployment.categories.keys().map(String::as_str).collect();
    crate::secretary::gate::apply(
        caps,
        policy,
        &known,
        deployment.zone,
        &changeset,
        crate::secretary::WRITES_AS,
    )
    .map_err(|unapplied| match unapplied {
        changes::Unapplied::Refused(refusal) | changes::Unapplied::Appending(refusal) => refusal,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use suzatary_base::capability::Parses;
    use suzatary_inbox::secretary::changes::Building;
    use suzatary_signatures::believed::Preview;

    /// One todo per token and expiry: the same expiry read again writes nothing, and a later one
    /// completes the earlier day's todo and writes its own.
    #[test]
    fn one_todo_per_expiry_and_a_later_one_completes_the_last() {
        let settables = suzatary_connect::settings::Settables::declared(
            suzatary_services::repos::TOKEN,
            suzatary_connect::settings::Declaration::Repos,
        );
        let name = Settable::mint(&settables, suzatary_services::repos::TOKEN).expect("declared");
        let untrusted = prodrome_data::policy::Untrusted::none();
        let at = Datetime::new(2026, 11, 4, 12, 0, 0, 0).expect("an instant");
        let building = Building {
            now: suzatary_base::zone::Moment {
                at,
                zone: suzatary_base::zone::Zone::UTC,
            },
            by: crate::secretary::WRITES_AS,
            categories: &[],
            untrusted: &untrusted,
            typeset: &Parses,
        };
        let day = |d| chrono::NaiveDate::from_ymd_opt(2026, 12, d).expect("a day");
        let mut chain = Preview::chain(&[]);
        let read = |chain: &mut Preview, expires: chrono::NaiveDate| -> Vec<Act> {
            let expiring = [(name.clone(), expires.and_hms_opt(8, 0, 0).expect("a time"))];
            let acts = acts(
                chain.sides(),
                at,
                &untrusted,
                &expiring,
                ("https://box.example.test/#/settings", ""),
            )
            .expect("the chain folds");
            if let Ok(changeset) = Changeset::new("suzatary", acts.clone()) {
                for event in changes::events_of(&changeset, chain, &building).expect("builds") {
                    chain.ahead(event).expect("lands");
                }
            }
            acts
        };
        let first = read(&mut chain, day(1));
        assert!(
            matches!(first.as_slice(), [Act::Add { todo: id, .. }] if *id == todo(&name, day(1))),
            "{first:?}"
        );
        assert!(
            read(&mut chain, day(1)).is_empty(),
            "the same expiry writes nothing"
        );
        let later = read(&mut chain, day(20));
        assert!(
            matches!(later.as_slice(), [Act::Complete { todo: old, .. }, Act::Add { todo: new, .. }]
                if *old == todo(&name, day(1)) && *new == todo(&name, day(20))),
            "{later:?}"
        );
        let open = suzatary_todo::todos::open_todos(chain.sides(), at, &untrusted).expect("folds");
        let ids: Vec<&str> = open.iter().map(|todo| todo.id.as_str()).collect();
        assert_eq!(ids, [todo(&name, day(20))]);
    }
}
