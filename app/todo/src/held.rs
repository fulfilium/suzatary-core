//! A todo as an edit of it starts: its record, and each candidate of its spec in force. The spec a
//! record holds is right for the instant the record was written, and a later write of the spec
//! leaves the record.

use prodrome_data::event::TodoId;
use prodrome_data::instant::instant_of;
use prodrome_data::policy::Untrusted;
use prodrome_fpl::fpl;
use prodrome_reading::groups;
use prodrome_term::term::Term;
use suzatary_base::capability::Datetime;
use suzatary_base::refusal::{Refusal, shown};
use suzatary_record::record::{Authored, Sides};
use suzatary_signatures::believed::Believed;

#[derive(Debug, Clone)]
pub struct Held {
    record: Authored,
    specs: Vec<Term>,
}

impl Held {
    /// # Errors
    /// The chain does not fold, or holds no record of `todo`.
    pub fn read(
        sides: &Sides,
        todo: &str,
        at: Datetime,
        untrusted: &Untrusted,
    ) -> Result<Held, Refusal> {
        let believed = Believed::of(sides, at, untrusted)
            .map_err(|failed| Refusal::internal(failed.to_string()))?;
        Self::of(&believed, todo)
    }

    /// # Errors
    /// The chain holds no record of `todo`.
    pub fn of(believed: &Believed, todo: &str) -> Result<Held, Refusal> {
        let id = TodoId::new(todo).map_err(|failed| Refusal::bad_request(failed.to_string()))?;
        let record = believed.record(&id).cloned().ok_or_else(|| {
            Refusal::not_found(format!("no todo with id {} on the chain", shown(todo)))
        })?;
        let specs = believed.specs.get(&id).cloned().unwrap_or_default();
        Ok(Held { record, specs })
    }

    #[must_use]
    pub fn record(&self) -> &Authored {
        &self.record
    }

    /// None for a todo with no priority; several for a conflict.
    #[must_use]
    pub fn specs(&self) -> &[Term] {
        &self.specs
    }

    /// The same todo with each candidate read as its stretch in force at `at`: a revision of what
    /// this answers drops the earlier and the later stretches.
    #[must_use]
    pub fn stretch(self, at: Datetime) -> Held {
        let at = instant_of(at);
        let specs = self
            .specs
            .iter()
            .map(|spec| groups::in_force(spec, at).clone())
            .collect();
        Held { specs, ..self }
    }

    /// The one spec `edit` makes of the candidates in force, where `Absent` stands for a todo with
    /// no priority.
    ///
    /// # Errors
    /// `edit` refuses a candidate, or makes different specs of two of them: writing either would
    /// drop the other unseen.
    pub fn respec(
        &self,
        mut edit: impl FnMut(&Term) -> Result<Term, Refusal>,
    ) -> Result<Term, Refusal> {
        let Some((first, rest)) = self.specs.split_first() else {
            return edit(&fpl::mk_absent());
        };
        let made = edit(first)?;
        for other in rest {
            if edit(other)? != made {
                return Err(Refusal::conflict(format!(
                    "{} holds two priorities written apart, and this edit would drop one of them",
                    shown(self.record.todo.as_str())
                )));
            }
        }
        Ok(made)
    }
}
