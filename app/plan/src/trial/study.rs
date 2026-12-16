//! The inputs of the trial of one store, read once, and the readings that vary over them.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::event::TodoId;
use prodrome_data::instant::Instant;
use prodrome_data::policy::Untrusted;
use prodrome_fpl::fpl::Prodrome;
use prodrome_reading::groups::Plan as GroupPlan;
use prodrome_term::term::{Bodies, Expanded, LIMIT, expand};
use suzatary_record::record::Node;

use super::jitter::Orders;
use super::{Days, Draw, Held, Jitter, Jittered, Key, Levels, Reading, Trial, chores};
use crate::ledger::Ledger;
use crate::priced::{self, Rows};

/// A store's rows with the plan, the ledger and the chores read from its history.
pub struct Study<'r> {
    rows: Rows<'r>,
    home: Prodrome,
    plan: GroupPlan,
    ledger: Ledger,
    chores: BTreeMap<TodoId, (Days, Instant)>,
    tree: Expanded,
    now: Instant,
}

impl<'r> Study<'r> {
    /// The study of the store `rows` hold, with its history in `nodes`, read at `now`. A store with
    /// no one root has none.
    #[must_use]
    pub fn of(
        rows: &Rows<'r>,
        nodes: &[Node],
        untrusted: &Untrusted,
        now: Instant,
    ) -> Option<Study<'r>> {
        let (stores, root) = rows.own_root(now)?;
        let plan = priced::plan(&[*rows], &stores, &root, now)?;
        let tree = expand(&plan.shape(&root)?.term().ok()?, Bodies::none(), LIMIT);
        Some(Study {
            rows: *rows,
            home: root.0,
            ledger: Ledger::of(nodes, now, untrusted),
            chores: chores(nodes, now, untrusted),
            plan,
            tree,
            now,
        })
    }

    /// The trial: the two readings of the store as it is written.
    #[must_use]
    pub fn trial(&self) -> Trial {
        self.read(&Levels::AsWritten)
    }

    fn read(&self, levels: &Levels<'_>) -> Trial {
        let reading = Reading::of(
            &self.rows,
            &self.plan,
            &self.ledger,
            &self.chores,
            self.tree.clone(),
            self.now,
            levels,
        );
        let entries = self.rows.entries();
        let today = match levels {
            Levels::AsWritten => priced::priced(entries, &self.plan, self.now),
            Levels::Moved(_) => {
                let prices = reading.today_prices(&self.home);
                priced::priced_by(entries, self.now, |at| {
                    prices.get(&Key::new(at.0.clone(), at.1.as_str())).copied()
                })
            }
        };
        reading.trial(today)
    }

    /// What each reading's order of the todos both price keeps over the draws of `jitter`, against
    /// the order with every level held flat as written. None where no todo is priced by both.
    #[must_use]
    pub fn jittered(&self, jitter: &Jitter) -> Option<Jittered> {
        let base = self.read(&Levels::Moved(&Draw::still())).orders();
        if base.today.is_empty() {
            return None;
        }
        let ids: BTreeSet<TodoId> = base.today.iter().cloned().collect();
        let drawn: Vec<Orders> = jitter
            .draws()
            .map(|draw| self.read(&Levels::Moved(&draw)).orders().among(&ids))
            .collect();
        Some(Jittered {
            today: Held::of(&base.today, drawn.iter().map(|orders| orders.today.clone())),
            links: Held::of(&base.links, drawn.iter().map(|orders| orders.links.clone())),
        })
    }
}
