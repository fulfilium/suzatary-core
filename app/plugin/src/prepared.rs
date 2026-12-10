//! The requests of one object, every one admitted, and their performance at most once.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use suzatary_base::capability::Secret;
use suzatary_health::health::plugin::{CredentialName, MAX_REQUESTS, PluginName, Refusal};
use suzatary_io_access::http::Req;
use suzatary_services::plugin::{Admitted, Allowed, Digest, Rendered, Sendable, Sends, Verb};

use crate::ledger::{Claim, Ledger, LedgerError};
use crate::run::unanswered;
use crate::{Effects, Object, RunError};

/// The bytes of an answer that a performance reads; only its status is kept.
const MAX_ANSWER: u64 = 64 * 1024;

/// Why an object has no requests to send.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Unperformed {
    /// The sink did not answer.
    #[error("{0}")]
    Render(RunError),
    /// The request at `place`, from 1, is not the manifest's, so none is sent.
    #[error("request {place} is refused: {refusal}")]
    Refused { place: usize, refusal: Refusal },
}

/// What a performance did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Performed {
    /// An earlier performance claimed the object.
    Already,
    /// A grant could not sign in, so nothing was claimed or sent and the object may be performed
    /// again.
    Unsigned(Refusal),
    /// The status of each request, or why it got none.
    Sent(Vec<Result<u16, Refusal>>),
}

/// The admitted requests that perform one object.
#[derive(Debug)]
pub struct Prepared {
    plugin: PluginName,
    object: Digest,
    requests: Vec<Sendable>,
    time: Duration,
}

impl Prepared {
    /// Admit every request of `rendered`, or none. Nothing is sent or claimed.
    ///
    /// # Errors
    /// [`Unperformed::Refused`] for the first request past [`MAX_REQUESTS`] or refused by
    /// [`Rendered::admit`].
    pub(crate) fn of(
        allowed: &Allowed,
        object: &Object,
        rendered: Vec<Rendered>,
        time: Duration,
    ) -> Result<Self, Unperformed> {
        if rendered.len() > MAX_REQUESTS {
            return Err(Unperformed::Refused {
                place: MAX_REQUESTS + 1,
                refusal: Refusal::TooManyRequests,
            });
        }
        let requests = rendered
            .into_iter()
            .enumerate()
            .map(|(at, request)| {
                request
                    .admit(allowed)
                    .map_err(|refusal| Unperformed::Refused {
                        place: at + 1,
                        refusal,
                    })
            })
            .collect::<Result<_, _>>()?;
        Ok(Self {
            plugin: allowed.name().clone(),
            object: object.digest(),
            requests,
            time,
        })
    }

    /// The requests, in the order the sink gave them.
    #[must_use]
    pub(crate) fn requests(&self) -> &[Sendable] {
        &self.requests
    }

    /// Sign in with each grant, claim the object in `ledger`, then send each request. A sign-in
    /// that fails takes no claim. The claim comes before the first request leaves, so a
    /// performance that stops half way is not repeated.
    ///
    /// # Errors
    /// [`LedgerError`] when the claim cannot be recorded; nothing is sent then.
    pub fn perform(self, effects: &Effects, ledger: &dyn Ledger) -> Result<Performed, LedgerError> {
        let deadline = Instant::now() + self.time;
        let tokens = match self.sign(effects, deadline) {
            Ok(tokens) => tokens,
            Err(refused) => return Ok(Performed::Unsigned(refused)),
        };
        match ledger.claim(&self.plugin, self.object)? {
            Claim::Already => Ok(Performed::Already),
            Claim::First => Ok(Performed::Sent(self.deliver(effects, deadline, &tokens))),
        }
    }

    /// Sign in and send each request with no claim: a replay over a tape's answers has nothing to
    /// claim.
    pub(crate) fn send(&self, effects: &Effects) -> Result<Vec<Result<u16, Refusal>>, Refusal> {
        let deadline = Instant::now() + self.time;
        let tokens = self.sign(effects, deadline)?;
        Ok(self.deliver(effects, deadline, &tokens))
    }

    /// The token of each request's grant, in the order of the requests; one sign-in for each grant.
    fn sign(&self, effects: &Effects, deadline: Instant) -> Result<Vec<Option<Secret>>, Refusal> {
        let mut minted = BTreeMap::new();
        self.requests
            .iter()
            .map(|request| {
                (request.grant())
                    .map(|grant| signed(grant, effects, deadline, &mut minted))
                    .transpose()
            })
            .collect()
    }

    fn deliver(
        &self,
        effects: &Effects,
        deadline: Instant,
        tokens: &[Option<Secret>],
    ) -> Vec<Result<u16, Refusal>> {
        (self.requests.iter().zip(tokens))
            .map(|(request, token)| deliver(request, token.as_ref(), effects, deadline))
            .collect()
    }
}

/// Send one request with the token of its grant, when it names one.
fn deliver(
    request: &Sendable,
    token: Option<&Secret>,
    effects: &Effects,
    deadline: Instant,
) -> Result<u16, Refusal> {
    let url = request.url().to_string();
    let body = request.body().to_vec();
    let mut req = match request.verb() {
        Verb::Post => Req::post(url, body),
        Verb::Put => Req::put(url, body),
    }
    .timeout(left(deadline)?)
    .limit(MAX_ANSWER);
    for (name, value) in request.headers().iter() {
        req = req.header(name, value);
    }
    if let Some(token) = token {
        req = req.bearer(token);
    }
    effects
        .http
        .send(req)
        .map(|answered| answered.status)
        .map_err(|failed| unanswered(&failed))
}

/// The token `grant` signs in for, minted once for all the requests of an object.
fn signed(
    grant: &Admitted<Sends>,
    effects: &Effects,
    deadline: Instant,
    tokens: &mut BTreeMap<CredentialName, Secret>,
) -> Result<Secret, Refusal> {
    if let Some(token) = tokens.get(grant.name()) {
        return Ok(token.clone());
    }
    let token = crate::bearer::mint(grant, effects, left(deadline)?)?;
    tokens.insert(grant.name().clone(), token.clone());
    Ok(token)
}

/// The time until `deadline`, refused once it has passed.
fn left(deadline: Instant) -> Result<Duration, Refusal> {
    deadline
        .checked_duration_since(Instant::now())
        .ok_or(Refusal::TimedOut)
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering::SeqCst};

    use suzatary_grant::Flow;
    use suzatary_io_access::http::{Http, Method, Resp, Scripted};
    use suzatary_services::plugin::Places;

    use super::*;
    use crate::ledger::Memory;
    use crate::{Wall, World};

    fn request(verb: Verb, path: &str) -> Rendered {
        Rendered {
            verb,
            url: format!("https://push.example.test/{path}"),
            headers: Vec::new(),
            body: b"two things wait".to_vec(),
            grant: None,
        }
    }

    /// A manifest whose one grant signs in with a device-code flow and sends under `/v1/`.
    fn allowing_a_grant() -> Allowed {
        let service = Places::parse(
            "G",
            None,
            Some("https://push.example.test"),
            &["/v1/".to_owned()],
        )
        .expect("places");
        Allowed::new("push", &["https://push.example.test"])
            .and_then(|allowed| {
                allowed.with_grant(
                    "PLUGIN_PUSH_SEND",
                    Flow::DeviceCode(
                        suzatary_grant::DeviceCode::declare(
                            "G",
                            (
                                "https://login.example.test/devicecode",
                                "https://login.example.test/token",
                            ),
                            "client-1",
                            "scope",
                        )
                        .expect("a flow"),
                    ),
                    &["send".to_owned()],
                    &[],
                    service,
                )
            })
            .expect("a manifest with a grant")
    }

    /// A retry, a second caller or a restart performs an object again: its requests are sent
    /// once, and another object is another claim.
    #[test]
    fn an_object_performed_twice_sends_its_requests_once() {
        let allowed = Allowed::new("push", &["https://push.example.test"]).expect("a manifest");
        let down = Arc::new(AtomicBool::new(false));
        let token_endpoint_down = Arc::clone(&down);
        let http = Arc::new(Scripted::new(move |req| {
            Ok(
                match (
                    req.url.ends_with("/token"),
                    token_endpoint_down.load(SeqCst),
                ) {
                    (true, true) => Resp::new(400, r#"{"error":"invalid_grant"}"#),
                    (true, false) => Resp::new(200, r#"{"access_token":"bearer"}"#),
                    (false, _) => Resp::new(200, ""),
                },
            )
        }));
        let world = World {
            at: Duration::ZERO,
            credentials: Arc::new(BTreeMap::from([(
                "PLUGIN_PUSH_SEND".to_owned(),
                "refresh-token".to_owned(),
            )])),
            answers: BTreeMap::new(),
            mailbox: None,
        };
        let effects = Effects {
            http: Arc::clone(&http) as Arc<dyn Http>,
            secrets: Arc::new(world),
            wall: Wall::System,
        };
        let ledger = Memory::default();
        let perform = |object: &Object| {
            let rendered = vec![request(Verb::Post, "a"), request(Verb::Put, "b")];
            Prepared::of(&allowed, object, rendered, Duration::from_secs(5))
                .expect("both requests are allowed")
                .perform(&effects, &ledger)
                .expect("the ledger answers")
        };
        let push = Object::new(b"a push".to_vec());
        assert_eq!(perform(&push), Performed::Sent(vec![Ok(200), Ok(200)]));
        assert_eq!(perform(&push), Performed::Already);
        let verbs: Vec<Method> = http.sent().iter().map(|req| req.method).collect();
        assert_eq!(
            verbs,
            [Method::Post, Method::Put],
            "the second call sent nothing"
        );
        assert_eq!(
            perform(&Object::new(b"another push".to_vec())),
            Performed::Sent(vec![Ok(200), Ok(200)])
        );
        assert_eq!(http.sent().len(), 4);

        // A grant that cannot sign in takes no claim, so the object is sent once it can.
        let signing = allowing_a_grant();
        let signed = |object: &Object| {
            let mut rendered = request(Verb::Post, "v1/a");
            rendered.grant = Some("PLUGIN_PUSH_SEND".to_owned());
            Prepared::of(&signing, object, vec![rendered], Duration::from_secs(5))
                .expect("the request is allowed")
                .perform(&effects, &ledger)
                .expect("the ledger answers")
        };
        let note = Object::new(b"a note".to_vec());
        let sent_to_push = || {
            let sent = http.sent();
            sent.iter()
                .filter(|req| req.url.contains("push.example.test"))
                .count()
        };
        down.store(true, SeqCst);
        assert!(matches!(
            signed(&note),
            Performed::Unsigned(Refusal::SignInFailed { .. })
        ));
        assert_eq!(sent_to_push(), 4, "nothing was sent");
        down.store(false, SeqCst);
        assert_eq!(signed(&note), Performed::Sent(vec![Ok(200)]));
        assert_eq!(signed(&note), Performed::Already);
        assert_eq!(sent_to_push(), 5);
    }
}
