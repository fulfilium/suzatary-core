//! `suzatary migrate-stores`: move the inbox and the conversations' lines off their old stored
//! forms (`docs/NOSHIMS-PLAN-2026-12-16.md`). The dry run counts and writes nothing; `--apply`
//! writes through the Prodrome's `rewrite`. This is the last code that parses the old forms, and
//! stage 5 of the plan deletes this file with them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use anyhow::{Context as _, bail};
use prodrome_dag::sign::Secret;
use prodrome_data::event::{Envelope, Hash};
use prodrome_store::rewrite::{self, Act, Moved, Outcome, Plan, Signers};
use suzatary_base::conversation_id::ConversationId;
use suzatary_base::reference::ProposalRef;
use suzatary_inbox::secretary::acts::Act as ProposedAct;
use suzatary_inbox::secretary::changes::Act as ChangeAct;
use suzatary_inbox::secretary::inbox;
use suzatary_inbox::secretary::inbox::ProposalId;
use suzatary_inbox::secretary::inbox_event::{InboxEvent, Said};
use suzatary_inbox::secretary::inbox_reading::Reading;
use suzatary_inbox::secretary::proposal::Proposal;
use suzatary_io_chains::objects::Objects;
use suzatary_lines::secretary::conversations::Conversations;
use suzatary_lines::secretary::line_event::LineEvent;
use suzatary_lines::secretary::restate::{Move, Restating};
use suzatary_lines::secretary::transcript;
use suzatary_signatures::signatures::{AGENT_KEY, BOX_KEY};
use suzatary_store::store::Reads as _;

use crate::instance::Instance;

pub mod readings;

#[derive(Debug, clap::Args)]
pub struct Args {
    /// Write the migration. Without it the command counts and writes nothing.
    #[arg(long)]
    apply: bool,
}

pub fn run(path: &Path, args: &Args) -> anyhow::Result<()> {
    let instance = Instance::open(path)?;
    migrate(
        &instance,
        &signers(&instance)?,
        args.apply,
        &mut std::io::stdout(),
    )
}

/// The migration of both stores; the lines' only after the inbox's.
pub fn migrate(
    instance: &Instance,
    signers: &Signers,
    apply: bool,
    out: &mut impl std::io::Write,
) -> anyhow::Result<()> {
    let inbox = instance.inbox_store();
    let conversations = instance.conversation_stores();
    let settled = InboxPlan::read(&inbox, conversations.conversations(), signers)?;
    writeln!(out, "inbox")?;
    settled.print(out)?;
    let restating = Restating::read(conversations.conversations())?;
    let lines = LinesPlan::of(&restating, &conversations.lines, signers)?;
    writeln!(out, "lines")?;
    lines.print(out, &restating)?;
    settled.refuse_while_standing()?;
    LinesPlan::refuse_while_unreadable(&restating)?;
    if !apply {
        writeln!(out, "wrote nothing; --apply writes both stores")?;
        return Ok(());
    }
    let moved = inbox.rewritten(&settled.plan, |event| settled.event(event), signers)?;
    writeln!(out, "inbox: {}", Tally::of(&moved))?;
    let stores = conversations.conversations();
    let fresh: Vec<_> = restating.fresh().map(|key| (key.name(), key)).collect();
    stores.keys.set_all(
        &fresh
            .iter()
            .map(|(name, key)| (name, *key))
            .collect::<Vec<_>>(),
    )?;
    let moved = conversations.lines.rewritten(
        &lines.plan,
        |line| restating.event(line, &lines.renamed),
        signers,
    )?;
    writeln!(out, "lines: {}", Tally::of(&moved))?;
    let destroyed = restating.destroy_replaced(stores)?;
    writeln!(
        out,
        "lines: destroyed {destroyed} key(s) of the seals replaced"
    )?;
    Ok(())
}

/// The box's key and the agent's, which sign again an object they signed that is written again.
fn signers(instance: &Instance) -> anyhow::Result<Signers> {
    let secrets = instance.secrets();
    let keys = [BOX_KEY, AGENT_KEY]
        .into_iter()
        .map(|name| {
            let seed = secrets
                .get(name, "migrate-stores signs again what it writes again")
                .map_err(|locked| anyhow::anyhow!("{name}: {locked}"))?
                .with_context(|| format!("{name} does not resolve"))?;
            Secret::new(seed.expose()).map_err(|_| anyhow::anyhow!("{name} is not a key's seed"))
        })
        .collect::<anyhow::Result<Vec<_>>>()?;
    Ok(keys.into_iter().collect())
}

/// What a rewrite did to the objects of one store, as counts.
struct Tally {
    stay: usize,
    renamed: usize,
    left: usize,
}

impl Tally {
    fn of(moved: &Moved) -> Self {
        let mut tally = Self {
            stay: 0,
            renamed: 0,
            left: 0,
        };
        for (_, outcome) in moved.iter() {
            match outcome {
                Outcome::Stays => tally.stay += 1,
                Outcome::Renamed(_) => tally.renamed += 1,
                Outcome::Left => tally.left += 1,
            }
        }
        tally
    }
}

impl std::fmt::Display for Tally {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{} object(s) stay, {} renamed, {} left out",
            self.stay, self.renamed, self.left
        )
    }
}

/// How a retired card stands, as the Inbox draws it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Stands {
    /// No answer settled it: the owner has not dismissed it.
    Standing,
    Settled,
}

/// The old form a retired card holds, by the constructor its stored act has.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Old {
    /// An add, an add-from or an update with a price form no build reads.
    Price,
    /// A reprice whose price is not a flat one.
    Reprice,
    /// A Google client or sign-in act.
    Client,
}

/// The inbox's plan: every object of a proposal that holds a retired act is left out, but for a
/// settled card's asking, which is written again as the box's record that the card was removed, so
/// a line that names it reads as removed and not as a card lost.
struct InboxPlan {
    plan: Plan,
    /// The settled retired cards, whose askings are written again as removed.
    removed: BTreeSet<ProposalId>,
    cards: BTreeMap<(Old, Stands), usize>,
    /// Standing cards, not retired, that name a proposal the plan leaves out.
    naming: usize,
    lacks: usize,
    snapshots: usize,
    tally: Tally,
}

impl InboxPlan {
    fn read(
        inbox: &Objects<InboxEvent>,
        conversations: Conversations<'_>,
        signers: &Signers,
    ) -> anyhow::Result<Self> {
        let fold =
            inbox::fold(inbox).map_err(|refused| anyhow::anyhow!("{}", refused.message()))?;
        let retired: BTreeMap<_, _> = fold
            .objects()
            .filter_map(|card| {
                let old = old_form(&card.asked.proposal)?;
                Some((card.id.clone(), (old, stands_of(&card.reading))))
            })
            .collect();
        let proposed = proposed_by_reference(conversations)?;
        let naming = fold
            .objects()
            .filter(|card| stands_of(&card.reading) == Stands::Standing)
            .filter_map(|card| named_by(&card.asked.proposal))
            .filter_map(|card| proposed.get(&(card.conversation.clone(), card.index)))
            .filter(|id| retired.contains_key(*id))
            .count();
        let objects = inbox.objects()?;
        let removed: BTreeSet<ProposalId> = retired
            .iter()
            .filter(|(_, (_, stands))| *stands == Stands::Settled)
            .map(|(id, _)| id.clone())
            .collect();
        let plan: Plan = objects
            .iter()
            .filter_map(|(name, object)| {
                let event = object.event()?;
                retired.contains_key(&event.proposal).then(|| {
                    (
                        *name,
                        match (&event.said, removed.contains(&event.proposal)) {
                            (Said::Asked(_), true) => Act::Again,
                            (
                                Said::Asked(_)
                                | Said::Responded(_)
                                | Said::Tapped(_)
                                | Said::Removed,
                                _,
                            ) => Act::Leave,
                        },
                    )
                })
            })
            .collect();
        let mut cards = BTreeMap::new();
        for key in retired.into_values() {
            *cards.entry(key).or_default() += 1;
        }
        let moved = rewrite::dry_run(
            inbox.inner(),
            &plan,
            |event| removing(&removed, event),
            signers,
        )?;
        Ok(Self {
            removed,
            naming,
            lacks: objects
                .iter()
                .filter_map(|(_, object)| object.event())
                .filter(|event| prodrome_data::event::canonical(*event).contains("google-client"))
                .count(),
            snapshots: objects
                .iter()
                .filter(|(_, object)| matches!(object, Envelope::Snapshot(_)))
                .count(),
            tally: Tally::of(&moved),
            plan,
            cards,
        })
    }

    /// What the rewrite writes in place of `event`, which the plan writes again.
    fn event(&self, event: &InboxEvent) -> InboxEvent {
        removing(&self.removed, event)
    }

    fn standing(&self) -> usize {
        self.cards
            .iter()
            .filter(|((_, stands), _)| *stands == Stands::Standing)
            .map(|(_, count)| count)
            .sum()
    }

    fn print(&self, out: &mut impl std::io::Write) -> std::io::Result<()> {
        for old in [Old::Price, Old::Reprice, Old::Client] {
            let count = |stands| self.cards.get(&(old.clone(), stands)).copied().unwrap_or(0);
            writeln!(
                out,
                "  {}: {} standing, {} settled",
                match old {
                    Old::Price => "an add or an update with an old price",
                    Old::Reprice => "a reprice whose price is not a flat one",
                    Old::Client => "an old Google client act",
                },
                count(Stands::Standing),
                count(Stands::Settled)
            )?;
        }
        writeln!(
            out,
            "  objects that name the Google client lack: {}",
            self.lacks
        )?;
        writeln!(
            out,
            "  standing cards that name a proposal left out: {}",
            self.naming
        )?;
        writeln!(out, "  root-signed snapshots: {}", self.snapshots)?;
        writeln!(out, "  {}", self.tally)
    }

    /// A retired card the owner has not dismissed still reads on a phone, and a standing card that
    /// names a proposal left out would point at nothing; the run waits for both.
    fn refuse_while_standing(&self) -> anyhow::Result<()> {
        match (self.standing(), self.naming) {
            (0, 0) => Ok(()),
            (standing, naming) => bail!(
                "{standing} retired card(s) and {naming} card(s) naming a proposal that goes stand: dismiss each in the Inbox, then run this again"
            ),
        }
    }
}

/// A settled retired card's asking becomes the box's record that the card was removed, with the
/// asking's instant and actor, so the key that signed it signs it again; every other event is itself.
fn removing(removed: &BTreeSet<ProposalId>, event: &InboxEvent) -> InboxEvent {
    match (&event.said, removed.contains(&event.proposal)) {
        (Said::Asked(_), true) => InboxEvent {
            said: Said::Removed,
            ..event.clone()
        },
        (Said::Asked(_) | Said::Responded(_) | Said::Tapped(_) | Said::Removed, _) => event.clone(),
    }
}

/// The old form a card's proposal holds, where it holds one.
fn old_form(proposal: &Proposal) -> Option<Old> {
    match proposal {
        Proposal::Act(ProposedAct::Retired(retired)) => Some(old_of(&retired.to_value())),
        Proposal::Changes(changes) => changes.acts().iter().find_map(|act| {
            let ChangeAct::Retired { retired, .. } = act else {
                return None;
            };
            Some(old_of(&retired.to_value()))
        }),
        Proposal::Email(_)
        | Proposal::Forward(_)
        | Proposal::Act(_)
        | Proposal::Remember { .. }
        | Proposal::Decide(_) => None,
    }
}

fn old_of(stored: &prodrome_data::literal::Value) -> Old {
    prodrome_data::literal::codec::arm(stored).map_or(Old::Price, |name| match name {
        "Reprice" => Old::Reprice,
        "GoogleClient" | "GoogleSignIn" => Old::Client,
        _ => Old::Price,
    })
}

/// The lines' plan, with the names that lines hold of other lines settled.
struct LinesPlan {
    plan: Plan,
    /// What each line written again is named after, by its old name, as the lines that name it
    /// hold it.
    renamed: BTreeMap<Hash, Hash>,
    tally: Tally,
}

impl LinesPlan {
    /// A line that names another line (`Again`, `Began`) is written again with the other's new
    /// name, and that changes its own name, so the names are asked again until they stop moving.
    fn of(
        restating: &Restating,
        lines: &Objects<LineEvent>,
        signers: &Signers,
    ) -> anyhow::Result<Self> {
        let plan: Plan = restating
            .moves()
            .map(|(name, motion)| {
                (
                    name,
                    match motion {
                        Move::Leave => Act::Leave,
                        Move::Again => Act::Again,
                    },
                )
            })
            .collect();
        let mut renamed = BTreeMap::new();
        for _ in 0..=restating.counts.again {
            let moved = rewrite::dry_run(
                lines.inner(),
                &plan,
                |line| restating.event(line, &renamed),
                signers,
            )?;
            let next: BTreeMap<Hash, Hash> = moved
                .iter()
                .filter_map(|(old, outcome)| match outcome {
                    Outcome::Renamed(new) => Some((*old, *new)),
                    Outcome::Stays | Outcome::Left => None,
                })
                .collect();
            if next == renamed {
                return Ok(Self {
                    plan,
                    renamed,
                    tally: Tally::of(&moved),
                });
            }
            renamed = next;
        }
        bail!("the names the lines hold of one another do not settle")
    }

    fn print(&self, out: &mut impl std::io::Write, restating: &Restating) -> std::io::Result<()> {
        let counts = &restating.counts;
        writeln!(
            out,
            "  {} line(s) in {} conversation(s); {} conversation(s) hold a line that moves",
            counts.lines, counts.conversations, counts.touched
        )?;
        for (kind, count) in &counts.left {
            writeln!(out, "  retired {kind} line(s) left out: {count}")?;
        }
        writeln!(
            out,
            "  written again: {} ({} with no kind, {} with no carry); slots sealed again: {}; slots left as stored: {}",
            counts.again, counts.unkinded, counts.uncarried, counts.sealed, counts.kept
        )?;
        writeln!(out, "  {}", self.tally)
    }

    fn refuse_while_unreadable(restating: &Restating) -> anyhow::Result<()> {
        match restating.counts.unreadable.len() {
            0 => Ok(()),
            count => bail!("{count} conversation(s) do not fold; nothing is written"),
        }
    }
}

/// How a card stands, as the Inbox draws it.
fn stands_of(reading: &Reading) -> Stands {
    match reading {
        Reading::One(answer) if answer.response.phase().settled() => Stands::Settled,
        Reading::One(_) | Reading::Standing | Reading::Conflict(_) | Reading::Unreadable(_) => {
            Stands::Standing
        }
    }
}

/// The conversation's proposal a card names, where it names one: a restore names the card it
/// applies, and an unlock the card it was last asked after.
fn named_by(proposal: &Proposal) -> Option<&ProposalRef> {
    let Proposal::Act(act) = proposal else {
        return None;
    };
    if let ProposedAct::Restore { card } = act {
        return Some(card);
    }
    if let ProposedAct::UnlockStore { after } = act {
        return after.as_ref();
    }
    None
}

/// The inbox name of each proposal a conversation made, by the reference a card names it by.
fn proposed_by_reference(
    conversations: Conversations<'_>,
) -> anyhow::Result<BTreeMap<(ConversationId, usize), ProposalId>> {
    let mut proposed = BTreeMap::new();
    for (id, read) in transcript::each(conversations)? {
        let Ok(read) = read else { continue };
        for asking in &read.stored().proposals {
            proposed.insert((id.clone(), asking.index), asking.object.clone());
        }
    }
    Ok(proposed)
}
