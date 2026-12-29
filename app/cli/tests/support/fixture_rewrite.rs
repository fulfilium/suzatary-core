//! `suzatary-dev fixture-rewrite`: the second world of the scene "stores that changed under a
//! replica" (`web/e2e/rewritten.test.ts`). It leaves out the change card of the fixture's
//! `lease` conversation, with every inbox object of its proposal, and the line that names it. So
//! every later line of that conversation takes a new name, and the Inbox is one that came back
//! without a card: it keeps its genesis, and a device that holds the card gives it back. The plan
//! is the scene's own, and a plain `rewrite` of the store library.

use std::path::Path;

use anyhow::Context as _;
use prodrome_dag::sign::Secret;
use prodrome_store::rewrite::{Act, Moved, Outcome, Plan, Signers};
use suzatary_base::conversation_id::ConversationId;
use suzatary_inbox::secretary::inbox_event::InboxEvent;
use suzatary_lines::secretary::line_event::LineEvent;
use suzatary_lines::secretary::line_shape::LineShape;
use suzatary_lines::secretary::transcript;
use suzatary_store::store::Reads as _;

use super::fixture::LEASE_CONVERSATION;
use crate::instance::Instance;

/// Rewrite the inbox and the lines of the fixture at `instance`, and print what was left out.
///
/// # Errors
/// An instance that does not open, a fixture with no lease card, or a rewrite that refuses.
pub fn run(instance: &Path) -> anyhow::Result<()> {
    use suzatary_connect::cast::keys::{AGENT, ROOT};
    let signers: Signers = [ROOT, AGENT]
        .into_iter()
        .map(|seed| Secret::new(seed).map_err(|_| anyhow::anyhow!("not a key's seed")))
        .collect::<anyhow::Result<Vec<_>>>()?
        .into_iter()
        .collect();
    let instance = Instance::open(instance)?;
    let stores = instance.conversation_stores();
    let read = transcript::read(
        stores.conversations(),
        &ConversationId::new(LEASE_CONVERSATION)?,
    )?;
    let card = read
        .stored()
        .proposals
        .first()
        .context("the lease conversation proposed nothing")?
        .object
        .clone();
    let line = read
        .lines()
        .iter()
        .find(|written| matches!(written.line.shape(), LineShape::Proposed { .. }))
        .context("the lease conversation holds no proposal line")?
        .name;
    let inbox = instance.inbox_store();
    let cards: Plan = inbox
        .objects()?
        .iter()
        .filter(|(_, object)| object.event().is_some_and(|event| event.proposal == card))
        .map(|(name, _)| (*name, Act::Leave))
        .collect();
    let inbox_moved = inbox.rewritten(&cards, InboxEvent::clone, &signers)?;
    let lines = Plan::from_iter([(line, Act::Leave)]);
    let lines_moved = stores.lines.rewritten(&lines, LineEvent::clone, &signers)?;
    println!(
        "{}",
        serde_json::json!({
            "card": card.to_string(),
            "inbox": counts(&inbox_moved),
            "lines": counts(&lines_moved),
        })
    );
    Ok(())
}

/// How many objects a rewrite left alone, wrote again and left out.
fn counts(moved: &Moved) -> serde_json::Value {
    let (mut stay, mut renamed, mut left) = (0, 0, 0);
    for (_, outcome) in moved.iter() {
        match outcome {
            Outcome::Stays => stay += 1,
            Outcome::Renamed(_) => renamed += 1,
            Outcome::Left => left += 1,
        }
    }
    serde_json::json!({ "stay": stay, "renamed": renamed, "left": left })
}
