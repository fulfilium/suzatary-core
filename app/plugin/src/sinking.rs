//! What a tape asks of a sink: the object to perform, and what the host must make of it.

use std::collections::BTreeMap;

use serde::Deserialize;
use suzatary_health::health::plugin::{HeaderName, PluginUrl};
use suzatary_services::plugin::{Sendable, Verb};

use crate::Object;
use crate::tape::{TapeError, plain};

/// The `[sink]` table of a tape, parsed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Sinking {
    object: Object,
    outcome: Outcome,
}

/// What the host must make of the object.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// It admits exactly these requests, in this order, and sends each.
    Sends(Vec<Expected>),
    /// It sends nothing, and the refusal's words say this.
    Refuses(String),
}

/// One request the tape expects, as the host reprints it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Expected {
    verb: Verb,
    url: String,
    headers: BTreeMap<String, String>,
    body: String,
    grant: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RawSink {
    object: String,
    refuses: Option<String>,
    #[serde(default)]
    sends: Vec<RawSent>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSent {
    method: RawVerb,
    url: String,
    #[serde(default)]
    headers: BTreeMap<String, String>,
    #[serde(default)]
    body: String,
    grant: Option<String>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum RawVerb {
    Post,
    Put,
}

impl RawSink {
    /// The table as a tape's grammar holds it.
    ///
    /// # Errors
    /// A binary object or body, an expected URL or header the host would not send, or a table
    /// that both sends and refuses.
    pub(crate) fn parse(self) -> Result<Sinking, TapeError> {
        if !plain(&self.object) {
            return Err(TapeError::SinkBinary);
        }
        let outcome = match (self.refuses, self.sends.is_empty()) {
            (Some(words), true) => Outcome::Refuses(words),
            (Some(_), false) => return Err(TapeError::SinkOutcome),
            (None, _) => Outcome::Sends(
                self.sends
                    .into_iter()
                    .enumerate()
                    .map(|(place, sent)| sent.parse(place + 1))
                    .collect::<Result<_, _>>()?,
            ),
        };
        Ok(Sinking {
            object: Object::new(self.object.into_bytes()),
            outcome,
        })
    }
}

impl RawSent {
    fn parse(self, place: usize) -> Result<Expected, TapeError> {
        if !plain(&self.body) {
            return Err(TapeError::SinkBinary);
        }
        let url = PluginUrl::parse(&self.url).ok_or(TapeError::Sent(place))?;
        let headers = self
            .headers
            .into_iter()
            .map(|(name, value)| {
                HeaderName::parse(&name)
                    .map(|name| (name.as_str().to_owned(), value))
                    .map_err(|_| TapeError::Sent(place))
            })
            .collect::<Result<_, _>>()?;
        Ok(Expected {
            verb: match self.method {
                RawVerb::Post => Verb::Post,
                RawVerb::Put => Verb::Put,
            },
            url: url.to_string(),
            headers,
            body: self.body,
            grant: self.grant,
        })
    }
}

impl Sinking {
    /// The object the tape gives the sink.
    #[must_use]
    pub(crate) fn object(&self) -> &Object {
        &self.object
    }

    #[must_use]
    pub(crate) fn outcome(&self) -> &Outcome {
        &self.outcome
    }
}

impl Expected {
    /// How `request` differs from this, in words, or `None` when it is this request.
    #[must_use]
    pub(crate) fn differs(&self, request: &Sendable) -> Option<String> {
        let headers: BTreeMap<&str, &str> = request.headers().iter().collect();
        let expected: BTreeMap<&str, &str> = self
            .headers
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
            .collect();
        let body = String::from_utf8_lossy(request.body());
        let grant = request.grant().map(|grant| grant.name().as_str());
        if request.verb() != self.verb {
            Some(format!(
                "its method is {:?}, not {:?}",
                request.verb(),
                self.verb
            ))
        } else if request.url().to_string() != self.url {
            Some("it goes to another URL".to_owned())
        } else if headers != expected {
            Some(format!("its headers are {headers:?}, not {expected:?}"))
        } else if body != self.body {
            Some(format!("its body is {body:?}, not {:?}", self.body))
        } else if grant != self.grant.as_deref() {
            Some(format!("its grant is {grant:?}, not {:?}", self.grant))
        } else {
            None
        }
    }
}
