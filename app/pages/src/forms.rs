//! The forms of a page that each send one act about one todo. The answer to an act names its todo, so it reaches the form
//! that asked, whichever form is open by then.

use std::collections::BTreeMap;

use prosopon::ToastKind;

use crate::runtime::{Effect, alert};

/// What stands in place of a form that is sent.
pub(crate) const SAVING: &str = "Saving…";

pub(crate) trait Draft {
    /// The todo the form is about.
    fn todo(&self) -> &str;

    /// Shows `words` in the form as the reason it was refused.
    fn refuse(&mut self, words: &str);
}

#[derive(Debug, Clone)]
enum Aside<F> {
    Typed(F),
    Sent(F),
}

/// At most one form is open. A form that is not open is kept as it was typed until it is opened again or saved.
#[derive(Debug, Clone)]
pub(crate) struct Forms<F> {
    open: Option<F>,
    /// By todo; never the todo of the open form.
    aside: BTreeMap<String, Aside<F>>,
}

impl<F> Default for Forms<F> {
    fn default() -> Self {
        Forms {
            open: None,
            aside: BTreeMap::new(),
        }
    }
}

impl<F: Draft> Forms<F> {
    pub(crate) fn opened(&self) -> Option<&F> {
        self.open.as_ref()
    }

    pub(crate) fn opened_mut(&mut self) -> Option<&mut F> {
        self.open.as_mut()
    }

    /// The open form, where it is about `todo`.
    pub(crate) fn open_on(&self, todo: &str) -> Option<&F> {
        self.opened().filter(|form| form.todo() == todo)
    }

    pub(crate) fn is_sent(&self, todo: &str) -> bool {
        matches!(self.aside.get(todo), Some(Aside::Sent(_)))
    }

    /// Opens the form that `make` gives from what was typed for `todo` before. A form that is sent does not open before
    /// its answer.
    pub(crate) fn open(&mut self, todo: &str, make: impl FnOnce(Option<F>) -> F) {
        if self.is_sent(todo) {
            return;
        }
        self.shut();
        let typed = match self.aside.remove(todo) {
            Some(Aside::Typed(form) | Aside::Sent(form)) => Some(form),
            None => None,
        };
        self.open = Some(make(typed));
    }

    /// Shuts the open form and keeps what is typed in it.
    pub(crate) fn shut(&mut self) {
        self.lay_aside(Aside::Typed);
    }

    /// Shuts the open form until its answer comes.
    pub(crate) fn send(&mut self) {
        self.lay_aside(Aside::Sent);
    }

    fn lay_aside(&mut self, how: fn(F) -> Aside<F>) {
        if let Some(form) = self.open.take() {
            self.aside.insert(form.todo().to_owned(), how(form));
        }
    }

    /// Shuts the open form and forgets it.
    pub(crate) fn forget(&mut self) {
        self.open = None;
    }

    pub(crate) fn saved(&mut self, todo: &str) {
        if self.is_sent(todo) {
            self.aside.remove(todo);
        }
    }

    /// The form that was sent holds the reason and opens again. Where another form is open, that one stays, and a toast
    /// names the todo that was refused.
    pub(crate) fn refused<A>(&mut self, todo: &str, words: String) -> Vec<Effect<A>> {
        let toast = || {
            vec![Effect::Toast {
                words: format!("{todo}: {words}"),
                kind: ToastKind::Error,
            }]
        };
        match self.aside.remove(todo) {
            Some(Aside::Sent(mut form)) => {
                form.refuse(&words);
                if self.open.is_some() {
                    self.aside.insert(todo.to_owned(), Aside::Typed(form));
                    toast()
                } else {
                    self.open = Some(form);
                    vec![alert(words)]
                }
            }
            Some(typed @ Aside::Typed(_)) => {
                self.aside.insert(todo.to_owned(), typed);
                toast()
            }
            None => toast(),
        }
    }
}
