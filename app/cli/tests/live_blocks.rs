//! Every record on the deployment's chains renders as a verified block, because a write is gated
//! on its block (`todos::render_current`) and a live record outside the block grammar would
//! refuse every later write to that todo; it skips with its reason where there is no chain.

use suzatary_base::capability::Clock;
use suzatary_io_chains::objects::Objects;
use suzatary_io_local::clock::SystemClock;
use suzatary_signatures::believed::ChainSides as _;

#[test]
fn every_live_record_renders_verified() {
    let Some(instance) = crate::this_box::instance() else {
        eprintln!("skipped: this checkout has no instance.toml");
        return;
    };
    let now = SystemClock.now();
    let mut seen = 0;
    for chain in &instance.chains {
        if !chain.events.is_dir() {
            continue;
        }
        let store = Objects::chain(suzatary_record::record::open(
            chain.events.clone(),
            chain.policy.untrusted.clone(),
        ));
        let sides = store.sides().expect("the live chain reads");
        let mut refused = Vec::new();
        for record in suzatary_signatures::believed::records(&sides.0, now)
            .into_values()
            .flatten()
        {
            seen += 1;
            if let Err(refusal) =
                suzatary_todo::todos::render_current(&sides, now, &chain.policy.untrusted, &record)
            {
                refused.push(format!(
                    "{}: {}",
                    record.header.todo.as_str(),
                    refusal.message()
                ));
            }
        }
        assert!(
            refused.is_empty(),
            "{}'s records outside the block grammar: {refused:#?}",
            chain.policy.name.as_str()
        );
    }
    if seen == 0 {
        eprintln!("skipped: this deployment's chains hold no records");
    }
}
