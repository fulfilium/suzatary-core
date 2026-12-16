//! The chains a changeset is drawn against, each read once for one reading.

use std::collections::BTreeMap;

use prodrome_data::policy::Untrusted;
use suzatary_base::capability::Typeset;
use suzatary_base::writer::Writer;
use suzatary_base::zone::Moment;
use suzatary_signatures::believed::Preview;

use crate::secretary::changes::{self, Building, Changeset, Shown};

/// Every chain read, by name, with what a build against it needs.
pub struct Against<'a> {
    chains: BTreeMap<String, (Preview, Untrusted)>,
    now: Moment,
    by: Writer,
    typeset: &'a dyn Typeset,
}

impl<'a> Against<'a> {
    /// `chains` holds each chain that was read; one missing is drawn as a refusal.
    #[must_use]
    pub fn new(
        chains: BTreeMap<String, (Preview, Untrusted)>,
        now: Moment,
        by: Writer,
        typeset: &'a dyn Typeset,
    ) -> Self {
        Self {
            chains,
            now,
            by,
            typeset,
        }
    }

    /// The changeset as its acts build against its chain now.
    #[must_use]
    pub fn shown(&self, changeset: &Changeset) -> Shown {
        let Some((nodes, untrusted)) = self.chains.get(changeset.chain()) else {
            return Shown::Refused(format!(
                "this box cannot read the chain {} that these acts are against",
                changeset.chain()
            ));
        };
        changes::shown(
            changeset,
            nodes,
            &Building {
                now: self.now,
                by: self.by,
                untrusted,
                typeset: self.typeset,
            },
        )
    }
}
