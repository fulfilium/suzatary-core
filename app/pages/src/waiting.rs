//! What waits on the owner, most urgent first, each row resolved to its card: the inbox's
//! proposals, each chain's open decisions, and what was settled today.

use std::collections::{BTreeMap, BTreeSet};

use chrono::NaiveDate;
use suzatary_api::wire::{DrawnCard, DrawnPayload, FoldPayload, WaitingPayload};
use suzatary_base::reference::Reference;
use suzatary_conversations::secretary::store::Unheld;
use suzatary_todo::wire::todo::{Block, Entry, EntryState, Fulfillment};
use suzatary_topics::wire::topics::{
    InboxProposal, InboxProposalsPayload, InboxState, ProposalRow, UnplacedProposal,
};
use viewtree::kit::Reading;

use crate::card::{asker_name, is_setup};
use crate::runtime::{Listens, Local};
use crate::zone::{self, Offset};
use prosopon::{read, watch};
use viewtree::Answer;

/// Named, not discovered: the login lands after the first paint, and the Inbox answers quickly.
pub(crate) const CHAINS: [&str; 2] = ["life", "suzatary"];

#[derive(Debug, Clone, Copy)]
pub(crate) enum Waiting<'a> {
    Proposal(&'a InboxProposal),
    Decision(&'a str, &'a Entry),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Where {
    Proposal(String, u32),
    Unresolved(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Standing<'a> {
    Open,
    Settled(&'static str, &'a str),
    Unreadable(&'a str),
}

#[must_use]
pub(crate) fn title(body: &str) -> String {
    body.lines()
        .next()
        .unwrap_or("")
        .chars()
        .filter(|c| !matches!(c, '#' | '*' | '_' | '\\' | '[' | ']'))
        .collect::<String>()
        .trim()
        .to_owned()
}

impl<'a> Waiting<'a> {
    #[must_use]
    pub(crate) fn key(self) -> &'a str {
        match self {
            Waiting::Proposal(p) => &p.id,
            Waiting::Decision(_, e) => &e.todo,
        }
    }

    #[must_use]
    pub(crate) fn standing(self) -> Standing<'a> {
        match self {
            Waiting::Proposal(p) => match &p.state {
                InboxState::Open {} => Standing::Open,
                InboxState::Completed { at } => Standing::Settled("Done", at),
                InboxState::Cancelled { at } => Standing::Settled("Cancelled", at),
                InboxState::Unreadable { reason } => Standing::Unreadable(reason),
            },
            Waiting::Decision(_, e) => match e.state {
                EntryState::Open => Standing::Open,
                EntryState::Completed => Standing::Settled("Done", &e.at),
                EntryState::Cancelled => Standing::Settled("Cancelled", &e.at),
            },
        }
    }

    #[must_use]
    pub(crate) fn source(self) -> String {
        match self {
            Waiting::Proposal(p) => asker_name(&p.by),
            Waiting::Decision(chain, _) => chain.to_owned(),
        }
    }

    #[must_use]
    pub(crate) fn asked(self) -> String {
        match self {
            Waiting::Proposal(p) => p.headline.clone(),
            Waiting::Decision(_, e) => {
                let t = title(e.authored.as_ref().map_or("", |a| a.body.as_str()));
                if t.is_empty() { e.todo.clone() } else { t }
            }
        }
    }

    #[must_use]
    pub(crate) fn at(self) -> Where {
        let named = |text: &str, key: &str| match text.parse::<Reference>() {
            Ok(Reference::Proposal(p)) => Where::Proposal(
                p.conversation.as_str().to_owned(),
                u32::try_from(p.index).unwrap_or(u32::MAX),
            ),
            Ok(Reference::Batch { chain, head }) => Where::Unresolved(format!(
                "batch {} on {} is not a card yet",
                head.as_str(),
                suzatary_base::chains::spoken(chain.as_str())
            )),
            Ok(
                r @ (Reference::Todo(_)
                | Reference::Global(_)
                | Reference::Mail { .. }
                | Reference::Thread { .. }
                | Reference::Briefing { .. }
                | Reference::Target(_)),
            ) => Where::Unresolved(format!(
                "a decision about {}:{key} has no card here",
                r.scheme()
            )),
            Err(_) => {
                Where::Unresolved("this decision names nothing this app recognises".to_owned())
            }
        };
        match self {
            Waiting::Proposal(p) => named(&p.asked.to_string(), &p.id),
            Waiting::Decision(_, e) => named(
                e.authored
                    .as_ref()
                    .map_or("", |a| a.detail.lines().next().unwrap_or("")),
                &e.todo,
            ),
        }
    }

    /// When it was asked, in milliseconds.
    pub(crate) fn since(self) -> Option<i64> {
        zone::ms(match self {
            Waiting::Proposal(p) => &p.at,
            Waiting::Decision(_, e) => &e.at,
        })
    }
}

#[must_use]
pub(crate) fn all<'a>(
    read: Option<&'a InboxProposalsPayload>,
    folds: &'a BTreeMap<String, Reading<FoldPayload>>,
) -> Vec<Waiting<'a>> {
    let proposals = read
        .into_iter()
        .flat_map(|r| r.proposals.iter())
        .map(Waiting::Proposal);
    let decisions = folds.iter().flat_map(|(chain, f)| match f {
        Reading::Val { v } => v
            .entries
            .iter()
            .filter(|e| {
                e.authored
                    .as_ref()
                    .is_some_and(|a| a.block == Block::Decision)
            })
            .map(|e| Waiting::Decision(chain, e))
            .collect::<Vec<_>>(),
        Reading::Loading | Reading::Error { .. } => Vec::new(),
    });
    proposals.chain(decisions).collect()
}

pub(crate) fn open<'w, 'a>(ws: &'w [Waiting<'a>]) -> impl Iterator<Item = Waiting<'a>> + 'w {
    ws.iter()
        .copied()
        .filter(|w| w.standing() == Standing::Open)
}

#[must_use]
pub(crate) fn settled_on<'a>(
    ws: &[Waiting<'a>],
    today: NaiveDate,
    offsets: &[Offset],
) -> Vec<(Waiting<'a>, &'static str, &'a str)> {
    let mut settled: Vec<(i64, (Waiting<'a>, &'static str, &'a str))> = ws
        .iter()
        .filter_map(|&w| match w.standing() {
            Standing::Settled(how, at) => {
                let ms = zone::ms(at)?;
                (zone::day_ms(offsets, ms) == today).then_some((ms, (w, how, at)))
            }
            Standing::Open | Standing::Unreadable(_) => None,
        })
        .collect();
    settled.sort_by_key(|s| std::cmp::Reverse(s.0));
    settled.into_iter().map(|(_, s)| s).collect()
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Conversation<'a> {
    pub(crate) id: &'a str,
    pub(crate) title: &'a str,
}

/// An unresolved row must not offer to perform anything.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Row<'a> {
    Card(Waiting<'a>, Conversation<'a>, &'a DrawnCard),
    Unresolved(Waiting<'a>),
}

impl<'a> Row<'a> {
    #[must_use]
    pub(crate) const fn waiting(self) -> Waiting<'a> {
        match self {
            Row::Card(w, ..) | Row::Unresolved(w) => w,
        }
    }

    /// The card with the id of its conversation.
    #[must_use]
    pub(crate) const fn card(self) -> Option<(&'a str, &'a ProposalRow)> {
        match self {
            Row::Card(_, conversation, card) => Some((conversation.id, &card.row)),
            Row::Unresolved(_) => None,
        }
    }

    #[must_use]
    pub(crate) fn setup(self) -> bool {
        match self {
            Row::Card(_, _, card) => is_setup(&card.row.card.by),
            Row::Unresolved(_) => false,
        }
    }

    /// Low is urgent. A proposal's price comes with its card, so one that has no card has none.
    fn urgency(self) -> f64 {
        match self {
            Row::Card(Waiting::Decision(_, e), ..) | Row::Unresolved(Waiting::Decision(_, e)) => {
                e.value
            }
            Row::Card(Waiting::Proposal(_), _, card) => card.value,
            Row::Unresolved(Waiting::Proposal(_)) => None,
        }
        .and_then(Fulfillment::number)
        .unwrap_or(f64::INFINITY)
    }
}

#[must_use]
pub(crate) const fn unheld(why: Unheld) -> &'static str {
    match why {
        Unheld::NotHeld => "the inbox holds no record of it",
        Unheld::Unasked => "it is answered and was never asked",
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Readings {
    pub(crate) proposals: Reading<InboxProposalsPayload>,
    pub(crate) decisions: BTreeMap<String, Reading<FoldPayload>>,
    pub(crate) waiting: Reading<Option<WaitingPayload>>,
    pub(crate) cards: BTreeMap<String, Reading<DrawnPayload>>,
    /// Every proposal a row named while the page stood, so a tapped card is read once settled.
    asked: BTreeMap<String, BTreeSet<usize>>,
    /// Why the latest ask of a conversation's cards failed where an earlier answer stands: the
    /// rows it holds keep their cards, and the rows it lacks say this.
    refused: BTreeMap<String, String>,
    /// Every row has been drawn once: a row added after that waits for its card alone, and the
    /// rows drawn stay, so a reading never empties a list the person is reading.
    drawn: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Watched {
    Proposals,
    Decisions(String),
    Waiting,
    Cards(String),
}

impl Readings {
    /// What the readings are read from: the proposals, what waits, each chain's decisions, and the
    /// cards of every conversation a row has named, each as it is asked now.
    pub(crate) fn listening<'a, H: 'a, A: 'a, S: 'a>(
        &'a self,
        hold: fn(Watched) -> H,
    ) -> impl Iterator<Item = Listens<H, A, S>> + 'a {
        let cards = self.asked.iter().map(|(conversation, asked)| {
            (
                Watched::Cards(conversation.clone()),
                Local::Cards {
                    conversation: conversation.clone(),
                    indices: asked.iter().copied().collect(),
                },
            )
        });
        let decisions = self.decisions.keys().map(|chain| {
            (
                Watched::Decisions(chain.clone()),
                Local::Decisions {
                    chain: chain.clone(),
                },
            )
        });
        [
            (Watched::Proposals, Local::Proposals),
            (Watched::Waiting, Local::Waiting),
        ]
        .into_iter()
        .chain(decisions)
        .chain(cards)
        .map(move |(ask, local)| watch(hold(ask), local))
    }

    #[must_use]
    pub(crate) fn of(chains: &[&str]) -> Readings {
        let decisions: BTreeMap<String, Reading<FoldPayload>> = chains
            .iter()
            .map(|c| ((*c).to_owned(), Reading::Loading))
            .collect();
        Readings {
            proposals: Reading::Loading,
            decisions,
            waiting: Reading::Loading,
            cards: BTreeMap::new(),
            asked: BTreeMap::new(),
            refused: BTreeMap::new(),
            drawn: false,
        }
    }

    /// Takes a reading, and asks for the proposals a row names that were not asked; a card read
    /// again keeps what it drew until the box answers.
    pub(crate) fn held(&mut self, w: Watched, r: Reading<Answer>) {
        match w {
            Watched::Proposals => self.proposals = read(r),
            Watched::Decisions(chain) => {
                self.decisions.insert(chain, read(r));
            }
            Watched::Waiting => self.waiting = read(r),
            Watched::Cards(conversation) => match (read(r), self.cards.get(&conversation)) {
                (Reading::Loading, Some(Reading::Val { .. })) => {}
                (Reading::Error { e }, Some(Reading::Val { .. })) => {
                    self.refused.insert(conversation, e);
                }
                (read, _) => {
                    self.refused.remove(&conversation);
                    self.cards.insert(conversation, read);
                }
            },
        }
        let named: Vec<(String, usize)> = open(&self.all())
            .filter_map(|w| match w.at() {
                Where::Proposal(c, index) => Some((c, index as usize)),
                Where::Unresolved(_) => None,
            })
            .collect();
        for (c, index) in named {
            self.asked.entry(c.clone()).or_default().insert(index);
            self.cards.entry(c).or_insert(Reading::Loading);
        }
        self.drawn = self.drawn || (self.read() && self.resolved());
    }

    #[must_use]
    pub(crate) fn all(&self) -> Vec<Waiting<'_>> {
        let read = match &self.proposals {
            Reading::Val { v } => Some(v),
            Reading::Loading | Reading::Error { .. } => None,
        };
        all(read, &self.decisions)
    }

    /// Waiting or not: what a tap's answer is read against once the box has settled it.
    #[must_use]
    pub(crate) fn card(&self, key: &crate::card::Key) -> Option<&ProposalRow> {
        match self.cards.get(&key.conversation)? {
            Reading::Val { v } => v
                .proposals
                .iter()
                .map(|card| &card.row)
                .find(|row| row.index == key.index as usize),
            Reading::Loading | Reading::Error { .. } => None,
        }
    }

    /// Whether the card still asks, `None` until its conversation's cards are read. A card that is
    /// no longer among them asks nothing.
    #[must_use]
    pub(crate) fn asks(&self, key: &crate::card::Key) -> Option<bool> {
        match self.cards.get(&key.conversation)? {
            Reading::Val { .. } => Some(self.card(key).is_some_and(|r| r.state.asks())),
            Reading::Loading | Reading::Error { .. } => None,
        }
    }

    /// A row whose conversation's cards are on their way is not drawn until they are.
    #[must_use]
    pub(crate) fn rows(&self) -> Vec<Row<'_>> {
        let mut rows: Vec<Row<'_>> = open(&self.all())
            .filter_map(|w| match w.at() {
                Where::Unresolved(_) => Some(Row::Unresolved(w)),
                Where::Proposal(c, index) => match self.cards.get_key_value(&c) {
                    Some((id, Reading::Val { v })) => v
                        .proposals
                        .iter()
                        .find(|card| card.row.index == index as usize)
                        .map(|card| {
                            Row::Card(
                                w,
                                Conversation {
                                    id,
                                    title: &v.title,
                                },
                                card,
                            )
                        })
                        .or_else(|| self.refused.contains_key(&c).then_some(Row::Unresolved(w))),
                    Some((_, Reading::Error { .. })) => Some(Row::Unresolved(w)),
                    Some((_, Reading::Loading)) | None => None,
                },
            })
            .collect();
        // Most urgent first, one without a price last, then as asked. A time is read by parsing it, so each row's is
        // read once; the second sort keeps that order among rows of one urgency.
        rows.sort_by_cached_key(|row| (row.waiting().since(), row.waiting().key()));
        rows.sort_by(|a, b| a.urgency().total_cmp(&b.urgency()));
        rows
    }

    #[must_use]
    pub(crate) fn problem(&self, w: Waiting<'_>) -> String {
        match w.at() {
            Where::Unresolved(problem) => problem,
            Where::Proposal(c, index) => match (self.cards.get(&c), self.refused.get(&c)) {
                (Some(Reading::Error { e }), _) | (Some(Reading::Val { .. }), Some(e)) => e.clone(),
                (Some(Reading::Val { .. } | Reading::Loading) | None, _) => {
                    format!("proposal {index} of conversation {c} could not be found")
                }
            },
        }
    }

    /// No open row's card is on its way.
    #[must_use]
    fn resolved(&self) -> bool {
        self.rows().len() == open(&self.all()).count()
    }

    #[must_use]
    pub(crate) fn unplaced(&self) -> Vec<(&str, &UnplacedProposal)> {
        match &self.waiting {
            Reading::Val { v: Some(v) } => v
                .unplaced
                .iter()
                .flat_map(|(conversation, lines)| lines.iter().map(|u| (conversation.as_str(), u)))
                .collect(),
            Reading::Val { v: None } | Reading::Loading | Reading::Error { .. } => Vec::new(),
        }
    }

    #[must_use]
    pub(crate) fn problems(&self) -> Vec<String> {
        let mut said = Vec::new();
        if let Reading::Error { e } = &self.proposals {
            said.push(format!("The Inbox did not read: {e}"));
        }
        if let Reading::Error { e } = &self.waiting {
            said.push(format!("What waits did not read: {e}"));
        }
        for (chain, f) in &self.decisions {
            if let Reading::Error { e } = f {
                said.push(format!(
                    "The {} chain did not answer: {e}",
                    suzatary_base::chains::spoken(chain)
                ));
            }
        }
        said
    }

    /// What waits is known, whether or not each card is drawn yet.
    #[must_use]
    pub(crate) fn read(&self) -> bool {
        !matches!(self.proposals, Reading::Loading)
            && self
                .decisions
                .values()
                .all(|f| !matches!(f, Reading::Loading))
    }

    /// Every card that waits is among `all`: no reading is out, and none failed.
    #[must_use]
    pub(crate) fn whole(&self) -> bool {
        matches!(self.proposals, Reading::Val { .. })
            && self
                .decisions
                .values()
                .all(|f| matches!(f, Reading::Val { .. }))
    }

    /// The rows, once every reading they are drawn from has answered, and not before.
    #[must_use]
    pub(crate) fn reply(&self) -> Reply<'_> {
        if self.read() && (self.drawn || self.resolved()) {
            Reply::Answered(self.rows())
        } else {
            Reply::Asking
        }
    }
}

/// What the Inbox may draw: nothing while a reading is out, then every row at once.
#[derive(Debug)]
pub(crate) enum Reply<'a> {
    Asking,
    Answered(Vec<Row<'a>>),
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;
    use serde_json::json;

    use super::*;

    proptest! {
        /// Ascending in urgency, one with no card or no price last, then as asked, a total order,
        /// whatever order the reading lists them in.
        #[test]
        fn what_waits_is_ordered_by_urgency_then_when_asked(asked in proptest::collection::vec((prop::option::of(prop::option::of(prop::sample::select(vec![0.2, 0.7]))), 1u8..4), 0..12)) {
            let proposals: Vec<InboxProposal> = asked.iter().enumerate().map(|(n, (_, day))| serde_json::from_value(json!({
                "id": format!("p{n}"), "asked": format!("proposal:c{n}/0"), "serves": null, "headline": "",
                "by": {"kind": "secretary"}, "why": "", "state": {"kind": "open"}, "at": format!("2026-09-0{day}T00:00:00Z"),
            })).expect("a proposal reads")).collect();
            let mut readings = Readings::of(&[]);
            readings.proposals = Reading::Val { v: InboxProposalsPayload { at: String::new(), proposals } };
            for (n, (card, _)) in asked.iter().enumerate() {
                let drawn = match card {
                    Some(value) => Reading::Val { v: DrawnPayload {
                        title: String::new(),
                        proposals: vec![DrawnCard { row: crate::card::tests::row("standing", ""), value: value.map(Fulfillment::Number) }],
                    } },
                    None => Reading::Error { e: "no answer".to_owned() },
                };
                readings.cards.insert(format!("c{n}"), drawn);
            }
            let rows = readings.rows();
            prop_assert_eq!(rows.len(), asked.len());
            for row in &rows {
                let n: usize = row.waiting().key()[1..].parse().expect("an index");
                prop_assert!(row.urgency().total_cmp(&asked[n].0.flatten().unwrap_or(f64::INFINITY)).is_eq());
            }
            let place = |row: Row<'_>| (row.waiting().since(), row.waiting().key().to_owned());
            for pair in rows.windows(2) {
                let urgency = pair[0].urgency().total_cmp(&pair[1].urgency());
                prop_assert!(urgency.then_with(|| place(pair[0]).cmp(&place(pair[1]))).is_lt());
            }
        }
    }
}
