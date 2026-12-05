//! The waits a write may add. A `waitingOn` may name a todo of the writer's own chain by
//! `todo:<chain>/<id>` only if the chain holds it, and may not close a loop of waits among open
//! todos. Other text, and references into another chain, are not judged here: the list reads them
//! and reports the ones it cannot follow.

use std::collections::{BTreeMap, BTreeSet};

use prodrome_data::literal::Datetime;
use prodrome_data::policy::Untrusted;
use suzatary_base::escape::string_text;
use suzatary_base::reference::{Reference, mentions};
use suzatary_base::refusal::{Refusal, shown};
use suzatary_record::record::Sides;
use suzatary_signatures::believed::Believed;

/// One chain's todos and the waits among its open ones, at the instant of a write.
#[derive(Debug, Clone)]
pub struct Waits {
    chain: String,
    held: BTreeSet<String>,
    /// Each open todo's blockers: the todos of this chain its `waitingOn` names.
    open: BTreeMap<String, BTreeSet<String>>,
}

impl Waits {
    /// The waits of a chain that holds no todo.
    #[must_use]
    pub fn empty(chain: &str) -> Waits {
        Waits {
            chain: chain.to_owned(),
            held: BTreeSet::new(),
            open: BTreeMap::new(),
        }
    }

    /// The waits of `sides`, read as the chain's trust policy believes them at `at`.
    ///
    /// # Errors
    /// The chain's functions do not fold.
    pub fn of(
        chain: &str,
        sides: &Sides,
        at: Datetime,
        untrusted: &Untrusted,
    ) -> Result<Waits, Refusal> {
        let believed = Believed::of(sides, at, untrusted).map_err(|failed| {
            Refusal::internal(format!("the chain could not be folded: {failed}"))
        })?;
        let open = believed
            .content
            .keys()
            .filter(|todo| believed.is_open(todo))
            .filter_map(|todo| Some((todo, believed.record(todo)?)))
            .map(|(todo, record)| {
                let text = string_text(record.payload.waiting_on.as_str());
                (todo.as_str().to_owned(), blockers(chain, &text))
            })
            .collect();
        Ok(Waits {
            chain: chain.to_owned(),
            held: believed
                .content
                .keys()
                .map(|todo| todo.as_str().to_owned())
                .collect(),
            open,
        })
    }

    /// `text` as the `waitingOn` of `todo`.
    ///
    /// # Errors
    /// It names a todo of this chain that the chain does not hold, `todo` itself, or a todo that
    /// waits on `todo` through open todos.
    pub fn admit(&self, todo: &str, text: &str) -> Result<(), Refusal> {
        let named = blockers(&self.chain, text);
        if named.contains(todo) {
            return Err(Refusal::bad_request(format!(
                "{} cannot wait on itself",
                shown(todo)
            )));
        }
        if let Some(unknown) = named.iter().find(|id| !self.held.contains(*id)) {
            return Err(Refusal::bad_request(format!(
                "waitingOn names todo:{}/{unknown}, which the chain does not hold",
                self.chain
            )));
        }
        match named.iter().find(|blocker| self.reaches(blocker, todo)) {
            None => Ok(()),
            Some(blocker) => Err(Refusal::conflict(format!(
                "{} cannot wait on {}: that todo already waits on it, through open todos",
                shown(todo),
                shown(blocker)
            ))),
        }
    }

    /// Whether `from` waits on `target`, directly or through open todos.
    fn reaches(&self, from: &str, target: &str) -> bool {
        let mut seen = BTreeSet::new();
        let mut walking = vec![from];
        while let Some(next) = walking.pop() {
            if next == target {
                return true;
            }
            if seen.insert(next) {
                walking.extend(
                    self.open
                        .get(next)
                        .into_iter()
                        .flatten()
                        .map(String::as_str),
                );
            }
        }
        false
    }
}

/// The ids of this chain's todos that `text` names by `todo:<chain>/<id>`.
fn blockers(chain: &str, text: &str) -> BTreeSet<String> {
    mentions(text)
        .into_iter()
        .filter_map(|reference| match reference {
            Reference::Todo(todo) if todo.chain.as_str() == chain => {
                Some(todo.id.as_str().to_owned())
            }
            Reference::Todo(_)
            | Reference::Global(_)
            | Reference::Mail { .. }
            | Reference::Thread { .. }
            | Reference::Briefing { .. }
            | Reference::Proposal(_)
            | Reference::Batch { .. }
            | Reference::Target(_) => None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use prodrome_data::event::Actor;
    use prodrome_fpl::fpl;
    use prodrome_todo::event::mk_completed;
    use suzatary_record::record::{MarkupSource, TodoEvent, mk_authored};
    use suzatary_signatures::believed::Preview;

    use super::*;

    fn at() -> Datetime {
        Datetime::new(2026, 9, 7, 12, 0, 0, 0).expect("a real instant")
    }

    fn todo(id: &str, waiting_on: &str) -> TodoEvent {
        mk_authored(
            id,
            at(),
            "ada",
            "todo",
            at(),
            MarkupSource::escaped(id),
            fpl::mk_flat(0.5).expect("a term"),
            Vec::new(),
            "",
            waiting_on,
            MarkupSource::empty(),
            None,
            Vec::new(),
            Vec::new(),
            "",
        )
        .expect("a record")
    }

    fn waits(events: &[TodoEvent]) -> Waits {
        let untrusted = Untrusted::of([Actor::new("triage").expect("valid")]);
        Waits::of("life", Preview::chain(events).sides(), at(), &untrusted).expect("folds")
    }

    fn refused(waits: &Waits, todo: &str, text: &str) -> String {
        waits
            .admit(todo, text)
            .expect_err("refused")
            .message()
            .to_owned()
    }

    #[test]
    fn a_wait_names_only_todos_the_chain_holds() {
        let waits = waits(&[todo("a", ""), todo("b", "")]);
        assert!(waits.admit("a", "todo:life/b, then the bank").is_ok());
        assert!(refused(&waits, "a", "todo:life/ghost").contains("does not hold"));
        assert!(waits.admit("a", "todo:other/ghost and mail:abc").is_ok());
    }

    #[test]
    fn a_todo_cannot_wait_on_itself() {
        let waits = waits(&[todo("a", "")]);
        assert!(refused(&waits, "a", "todo:life/a").contains("itself"));
        assert!(refused(&waits, "new", "todo:life/new").contains("itself"));
    }

    #[test]
    fn a_wait_that_closes_a_loop_is_refused_at_any_length() {
        let two = waits(&[todo("a", "todo:life/b"), todo("b", "")]);
        assert!(refused(&two, "b", "todo:life/a").contains("already waits on it"));
        let three = waits(&[
            todo("a", "todo:life/b"),
            todo("b", "todo:life/c"),
            todo("c", ""),
        ]);
        assert!(refused(&three, "c", "todo:life/a").contains("already waits on it"));
        assert!(three.admit("c", "").is_ok());
    }

    #[test]
    fn a_chain_and_a_diamond_are_not_loops() {
        let diamond = waits(&[
            todo("a", "todo:life/b todo:life/c"),
            todo("b", "todo:life/d"),
            todo("c", "todo:life/d"),
            todo("d", ""),
        ]);
        assert!(diamond.admit("c", "todo:life/d").is_ok());
        assert!(diamond.admit("e", "todo:life/a todo:life/d").is_ok());
    }

    #[test]
    fn a_closed_todo_closes_no_loop() {
        let waits = waits(&[
            todo("a", "todo:life/b"),
            todo("b", ""),
            mk_completed("a", at(), "ada", "").expect("a completion"),
        ]);
        assert!(waits.admit("b", "todo:life/a").is_ok());
    }
}
