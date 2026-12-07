//! The one way to state a test over a real server: a [`World`] built in a line, steps that each
//! return a [`Reply`], and `Reply::expect`, the one check. A case that differs from another only
//! in its inputs is a row of a table that loops over `World` and `expect`.

use std::sync::Arc;

use serde_json::Value;

use super::{Fakes, Running, Server};

/// What a test starts: Ada, the writer, at `v4`; `guest()` adds a viewer at `v6`. Every other
/// variation is a closure over the [`Fakes`] or the [`Server`], whose own builders name it.
type Tune = Box<dyn FnOnce(&Fakes, Server) -> Server>;

#[must_use]
pub struct World {
    fakes: Fakes,
    viewers: Vec<suzatary_base::capability::Login>,
    whois: super::FakeWhois,
    this_box: Vec<std::net::IpAddr>,
    tune: Tune,
}

impl World {
    pub fn ada(tag: &str) -> Self {
        Self {
            fakes: Fakes::new(tag),
            viewers: vec![super::ada()],
            whois: super::FakeWhois::new().naming(super::v4(), super::ada()),
            this_box: Vec::new(),
            tune: Box::new(|_, server| server),
        }
    }

    pub fn guest(mut self) -> Self {
        let guest = super::login("guest@example.com");
        self.whois = self.whois.naming(super::v6(), guest.clone());
        self.viewers.push(guest);
        self
    }

    pub fn model(self, model: super::FakeModel) -> Self {
        self.faked(|fakes| fakes.model(model))
    }

    pub fn faked(mut self, change: impl FnOnce(Fakes) -> Fakes) -> Self {
        self.fakes = change(self.fakes);
        self
    }

    pub fn served(self, change: impl FnOnce(Server) -> Server + 'static) -> Self {
        self.served_over(|_, server| change(server))
    }

    /// [`World::served`] for a change that needs the fakes the server stands over.
    pub fn served_over(mut self, change: impl FnOnce(&Fakes, Server) -> Server + 'static) -> Self {
        let before = self.tune;
        self.tune = Box::new(move |fakes, server| change(fakes, before(fakes, server)));
        self
    }

    /// The addresses the daemon names as this box itself.
    pub fn this_box(mut self, addresses: Vec<std::net::IpAddr>) -> Self {
        self.this_box = addresses;
        self
    }

    pub fn start(self) -> Live {
        let deployment = super::deployment(self.viewers, [(super::ada(), super::actor("ada"))]);
        let fakes = Arc::new(self.fakes.whois(self.whois));
        let server = Server::new(Arc::clone(&fakes), deployment, self.this_box);
        let running = (self.tune)(&fakes, server).start();
        Live { running, fakes }
    }
}

/// A started server: the handles `Running` keeps, the fakes it was built over, and the steps.
pub struct Live {
    pub running: Running,
    pub fakes: Arc<Fakes>,
}

impl std::ops::Deref for Live {
    type Target = Running;
    fn deref(&self) -> &Running {
        &self.running
    }
}

impl Live {
    pub fn post(&self, step: &str, path: &str, body: &Value) -> Reply {
        let mut response = super::act(&format!("{}{path}", self.base), body);
        Reply::of(step, &mut response)
    }

    pub fn get(&self, step: &str, path: &str) -> Reply {
        let mut response = super::get(&format!("{}{path}", self.base));
        Reply::of(step, &mut response)
    }

    /// `verb` (`tap`, `dismiss`) on proposal `index` of `conversation`.
    pub fn proposal(
        &self,
        step: &str,
        conversation: &str,
        index: usize,
        verb: &str,
        body: &Value,
    ) -> Reply {
        let path = format!("/api/secretary/conversations/{conversation}/proposals/{index}/{verb}");
        // A device answers a card by an object it signs; `act_card` is that, and the route for what is still one.
        let mut response = super::act_card(&format!("{}{path}", self.base), body);
        Reply::of(step, &mut response)
    }
}

/// An answer, with the name of the step that earned it.
pub struct Reply {
    step: String,
    pub status: u16,
    pub body: Value,
}

impl Reply {
    fn of(step: &str, response: &mut ureq::http::Response<ureq::Body>) -> Self {
        Self {
            step: step.to_owned(),
            status: super::status(response),
            body: response.body_mut().read_json().unwrap_or(Value::Null),
        }
    }

    /// The one check: the status is `status` and every JSON pointer of the body meets its
    /// [`Want`] (`""` is the whole body). A miss names the step and the pointer, shows both
    /// values and the body, and returns nothing: a later row does not run on a wrong answer.
    pub fn expect(self, status: u16, wants: &[(&str, Want)]) -> Self {
        assert_eq!(
            self.status, status,
            "step `{}`: status, with body {}",
            self.step, self.body
        );
        check(&self.step, &self.body, wants);
        self
    }
}

/// `Reply::expect`'s rows over a body a step already returned.
pub fn check(step: &str, body: &Value, wants: &[(&str, Want)]) {
    for (pointer, want) in wants {
        let got = body.pointer(pointer);
        assert!(
            want.holds(got),
            "step `{step}`: at `{pointer}` want {want:?}, got {got:?}, in {body}"
        );
    }
}

/// What one pointer of a body must be.
#[derive(Debug)]
pub enum Want {
    Is(Value),
    /// A value whose text (a string as it is, anything else as its JSON print) holds the text.
    Has(String),
    /// A value whose text does not hold the text, or no value.
    Lacks(String),
    Absent,
}

pub fn is(value: impl Into<Value>) -> Want {
    Want::Is(value.into())
}

pub fn has(text: &str) -> Want {
    Want::Has(text.to_owned())
}

pub fn lacks(text: &str) -> Want {
    Want::Lacks(text.to_owned())
}

impl Want {
    fn holds(&self, got: Option<&Value>) -> bool {
        match (self, got) {
            (Self::Is(want), Some(got)) => want == got,
            (Self::Has(text), Some(got)) => text_of(got).contains(text),
            (Self::Lacks(text), Some(got)) => !text_of(got).contains(text),
            (Self::Lacks(_) | Self::Absent, None) => true,
            (Self::Is(_) | Self::Has(_), None) | (Self::Absent, Some(_)) => false,
        }
    }
}

fn text_of(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_owned)
}
