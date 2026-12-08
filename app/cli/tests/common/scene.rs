//! The one way to state a test over a real server: a [`World`] built in a line, steps that each
//! return a [`Reply`], and `Reply::expect`, the one check. A case that differs from another only
//! in its inputs is a row of a table that loops over `World` and `expect`.

use std::sync::Arc;

use prodrome_dag::sign::Secret;
use serde_json::{Value, json};

use super::{Fakes, Running, Server};

/// What a test starts: Ada, the writer, at `v4`; `guest()` adds a viewer at `v6`. Every other
/// variation is a closure over the [`Fakes`] or the [`Server`], whose own builders name it.
type Tune = Box<dyn FnOnce(&Fakes, Server) -> Server>;

#[must_use]
pub struct World {
    fakes: Fakes,
    viewers: Vec<suzatary_base::capability::Login>,
    writers: Vec<(
        suzatary_base::capability::Login,
        prodrome_data::event::Actor,
    )>,
    whois: super::FakeWhois,
    this_box: Vec<std::net::IpAddr>,
    signing: Option<Signing>,
    tune: Tune,
}

/// A box whose chain is rooted at `keys` and which trusts each listed key at the terminal.
struct Signing {
    keys: suzatary_signatures::signatures::BoxKeys,
    trusted: Vec<(prodrome_data::event::Actor, prodrome_data::sign::PublicKey)>,
}

impl World {
    pub fn ada(tag: &str) -> Self {
        Self {
            fakes: Fakes::new(tag),
            viewers: vec![super::ada()],
            writers: vec![(super::ada(), super::actor("ada"))],
            whois: super::FakeWhois::new().naming(super::v4(), super::ada()),
            this_box: Vec::new(),
            signing: None,
            tune: Box::new(|_, server| server),
        }
    }

    pub fn guest(mut self) -> Self {
        let guest = super::login("guest@example.com");
        self.whois = self.whois.naming(super::v6(), guest.clone());
        self.viewers.push(guest);
        self
    }

    /// A second writer, `name@example.com` acting as `name`, whom the daemon names at `at`.
    pub fn writer(mut self, name: &str, at: std::net::IpAddr) -> Self {
        let login = super::login(&format!("{name}@example.com"));
        self.whois = self.whois.naming(at, login.clone());
        self.viewers.push(login.clone());
        self.writers.push((login, super::actor(name)));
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

    /// The box's chain is rooted at `keys`, the box signs with them, and each of `trusted` is a
    /// key the terminal trusted for its actor before the server starts.
    pub fn rooted(
        mut self,
        keys: suzatary_signatures::signatures::BoxKeys,
        trusted: Vec<(prodrome_data::event::Actor, prodrome_data::sign::PublicKey)>,
    ) -> Self {
        self.signing = Some(Signing { keys, trusted });
        self
    }

    pub fn start(self) -> Live {
        let mut deployment = super::deployment(self.viewers, self.writers);
        let fakes = Arc::new(self.fakes.whois(self.whois));
        let mut tune = self.tune;
        if let Some(Signing { keys, trusted }) = self.signing {
            for (actor, key) in &trusted {
                suzatary_signatures::signatures::trust(&fakes.chain, keys.root(), actor, key)
                    .expect("trusted at the terminal");
            }
            deployment.chains =
                suzatary_base::chains::Chains::of(vec![suzatary_base::chains::ChainPolicy {
                    root: keys.root().public(),
                    ..super::chain()
                }])
                .expect("one chain");
            let before = tune;
            tune = Box::new(move |fakes, server| before(fakes, server).keys(keys));
        }
        let server = Server::new(Arc::clone(&fakes), deployment, self.this_box);
        let running = tune(&fakes, server).start();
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

    /// `bytes` put at `path` as the owner's phone, under the nonce every test device draws.
    pub fn put(&self, step: &str, path: &str, bytes: &[u8]) -> Reply {
        self.put_drawing(step, path, bytes, super::NONCE)
    }

    /// [`Live::put`] under a nonce of its own: a second request for the same bytes.
    pub fn put_drawing(&self, step: &str, path: &str, bytes: &[u8], nonce: &str) -> Reply {
        let mut response = super::put_bytes(&format!("{}{path}", self.base), bytes, nonce);
        Reply::of(step, &mut response)
    }

    pub fn get(&self, step: &str, path: &str) -> Reply {
        let mut response = super::get(&format!("{}{path}", self.base));
        Reply::of(step, &mut response)
    }

    /// `post` as the device holding `key`, with the nonce every test device draws.
    pub fn post_as(&self, step: &str, path: &str, body: &Value, key: &Secret) -> Reply {
        let mut response = super::act_signed(&format!("{}{path}", self.base), body, key);
        Reply::of(step, &mut response)
    }

    /// `post` with no signature at all.
    pub fn post_unsigned(&self, step: &str, path: &str, body: &Value) -> Reply {
        let mut response = super::act_unsigned(&format!("{}{path}", self.base), body);
        Reply::of(step, &mut response)
    }

    /// `get` signed by the device holding `key`.
    pub fn get_as(&self, step: &str, path: &str, key: &Secret) -> Reply {
        let mut response = super::get_signed(&format!("{}{path}", self.base), key);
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

    pub fn tap(&self, conversation: &str, index: usize, body: &Value) -> Reply {
        self.proposal(
            &format!("tap {conversation}/{index}"),
            conversation,
            index,
            "tap",
            body,
        )
    }

    /// A tap that answers 200 and leaves card `index` in `state`; the answer.
    pub fn tapped(&self, conversation: &str, index: usize, body: &Value, state: &str) -> Value {
        let state_at = format!("/proposals/{index}/state");
        self.tap(conversation, index, body)
            .expect(200, &[(&state_at, is(state))])
            .body
    }

    pub fn dismiss(&self, conversation: &str, index: usize, reason: &str) -> Reply {
        let step = format!("dismiss {conversation}/{index}");
        self.proposal(
            &step,
            conversation,
            index,
            "dismiss",
            &json!({ "reason": reason }),
        )
    }

    /// `Reply::expect`'s rows over conversation `id` as the box now holds it; the reading.
    pub fn read(&self, step: &str, id: &str, wants: &[(&str, Want)]) -> Value {
        let body = super::reading(&self.base, id, &[]);
        check(step, &body, wants);
        body
    }

    /// The lines of the overview's `group` group (all of them when `None`).
    pub fn lines(&self, group: Option<&str>) -> Vec<Value> {
        let page = self.get("overview", "/api/overview").expect(200, &[]).body;
        page["groups"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|each| group.is_none_or(|wanted| each["group"] == wanted))
            .flat_map(|each| each["lines"].as_array().cloned().unwrap_or_default())
            .collect()
    }
}

/// An answer, with the name of the step that earned it: its status, headers, raw text and the
/// JSON the text reads as (`Null` where it is none).
pub struct Reply {
    step: String,
    pub status: u16,
    pub body: Value,
    pub text: String,
    headers: ureq::http::HeaderMap,
}

impl Reply {
    fn of(step: &str, response: &mut ureq::http::Response<ureq::Body>) -> Self {
        let status = super::status(response);
        let headers = response.headers().clone();
        let text = response.body_mut().read_to_string().unwrap_or_default();
        Self {
            step: step.to_owned(),
            status,
            body: serde_json::from_str(&text).unwrap_or(Value::Null),
            text,
            headers,
        }
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).and_then(|value| value.to_str().ok())
    }

    /// The header `name` is `value`.
    pub fn with_header(self, name: &str, value: &str) -> Self {
        assert_eq!(
            self.header(name),
            Some(value),
            "step `{}`: header {name}",
            self.step
        );
        self
    }

    /// The answer carries no header `name`.
    pub fn without_header(self, name: &str) -> Self {
        assert_eq!(
            self.header(name),
            None,
            "step `{}`: header {name}",
            self.step
        );
        self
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

/// `check` over a text: each [`Want`] holds of the whole text.
pub fn text<const N: usize>(step: &str, text: &str, wants: [Want; N]) {
    let rows: Vec<(&str, Want)> = wants.into_iter().map(|want| ("", want)).collect();
    check(step, &Value::String(text.to_owned()), &rows);
}

/// A command that must have succeeded.
pub fn took(step: &str, run: &std::process::Output) {
    let said = String::from_utf8_lossy(&run.stderr);
    assert!(run.status.success(), "step `{step}`: {said}");
}

/// A command that must have failed, with each [`Want`] true of what it said; that text.
pub fn refused<const N: usize>(step: &str, run: &std::process::Output, wants: [Want; N]) -> String {
    let said = String::from_utf8_lossy(&run.stderr).into_owned();
    assert!(
        !run.status.success(),
        "step `{step}`: taken, and said {said}"
    );
    text(step, &said, wants);
    said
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
    /// An array of this many items.
    Len(usize),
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
            (Self::Len(len), Some(got)) => got.as_array().is_some_and(|items| items.len() == *len),
            (Self::Lacks(_) | Self::Absent, None) => true,
            (Self::Is(_) | Self::Has(_) | Self::Len(_), None) | (Self::Absent, Some(_)) => false,
        }
    }
}

fn text_of(value: &Value) -> String {
    value
        .as_str()
        .map_or_else(|| value.to_string(), str::to_owned)
}
