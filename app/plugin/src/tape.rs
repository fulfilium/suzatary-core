//! A tape: a recorded list of requests and their answers that stands in for the network, with the
//! instant a run over it is replayed at and the grant the run is given.
//!
//! A tape is plain text, so a scan reads every byte of it: each answer's body is UTF-8 with no
//! control character but a tab and a line end. A request that is not on the tape is never sent.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use serde::Deserialize;
use suzatary_base::capability::Secret;
use suzatary_health::health::plugin::PluginUrl;
use suzatary_io_access::http::{Http, HttpError, Req, Resp};
use suzatary_io_access::secrets::{Resolves, SecretError};

use crate::{Effects, Keeps, Rotated, Wall};

/// A tape, parsed: every URL on it reprinted as the host sends it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tape {
    at: Duration,
    origins: Vec<String>,
    credentials: BTreeMap<String, String>,
    answers: BTreeMap<String, (u16, String)>,
}

/// Why a tape was refused. It names a URL only by its place on the tape, since a credential's
/// URL is a secret on a tape recorded from a real account.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum TapeError {
    /// Not a tape's TOML.
    #[error("not a tape: {0}")]
    Toml(String),
    /// `at` is not an RFC 3339 instant at or after 1970.
    #[error("its `at` is not an RFC 3339 instant after 1970: {0:?}")]
    At(String),
    /// A URL that is not one the host sends.
    #[error("answer {0} has a URL the host would not send")]
    Url(usize),
    /// Two answers for one request.
    #[error("answer {0} answers a request an earlier answer answers")]
    Twice(usize),
    /// A body with a control character, which a scan cannot read as text.
    #[error("answer {0} has a body that is not plain text")]
    Binary(usize),
}

/// The tape as its file spells it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    at: String,
    #[serde(default)]
    origins: Vec<String>,
    #[serde(default)]
    credentials: BTreeMap<String, String>,
    #[serde(default)]
    answers: Vec<RawAnswer>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawAnswer {
    url: String,
    status: u16,
    body: String,
}

impl Tape {
    /// Parse a tape's text.
    ///
    /// # Errors
    /// Each [`TapeError`]: the grammar, the instant, a URL, a request answered twice, a binary body.
    pub fn parse(text: &str) -> Result<Self, TapeError> {
        let raw: Raw = toml::from_str(text).map_err(|e| TapeError::Toml(e.message().to_owned()))?;
        let at = chrono::DateTime::parse_from_rfc3339(&raw.at)
            .ok()
            .and_then(|at| {
                let seconds = u64::try_from(at.timestamp()).ok()?;
                Some(Duration::new(seconds, at.timestamp_subsec_nanos()))
            })
            .ok_or_else(|| TapeError::At(raw.at.clone()))?;
        let mut answers = BTreeMap::new();
        for (place, answer) in raw.answers.into_iter().enumerate() {
            let place = place + 1;
            let url = PluginUrl::parse(&answer.url).ok_or(TapeError::Url(place))?;
            let text = |c: char| !c.is_control() || matches!(c, '\t' | '\n' | '\r');
            if !answer.body.chars().all(text) {
                return Err(TapeError::Binary(place));
            }
            if answers
                .insert(url.to_string(), (answer.status, answer.body))
                .is_some()
            {
                return Err(TapeError::Twice(place));
            }
        }
        Ok(Self {
            at,
            origins: raw.origins,
            credentials: raw.credentials,
            answers,
        })
    }

    /// The origins the run's grant allows, as the tape spells them; the grant's door parses
    /// them.
    #[must_use]
    pub fn origins(&self) -> &[String] {
        &self.origins
    }

    /// The names of the credentials the run's grant declares.
    pub fn credentials(&self) -> impl Iterator<Item = &str> {
        self.credentials.keys().map(String::as_str)
    }

    /// What a run over this tape reaches: the tape for the network and the secret store, and a
    /// wall clock stopped at its `at`.
    #[must_use]
    pub fn effects(self) -> Effects {
        let at = self.at;
        let tape = Arc::new(self);
        Effects {
            http: Arc::clone(&tape) as Arc<dyn Http>,
            secrets: tape,
            wall: Wall::At(at),
        }
    }
}

impl Http for Tape {
    fn send(&self, req: Req) -> Result<Resp, HttpError> {
        let (status, body) = self
            .answers
            .get(&req.url)
            .ok_or_else(|| HttpError::NotSent("the request is not on the tape".to_owned()))?;
        Ok(Resp {
            status: *status,
            headers: Vec::new(),
            body: body.clone().into_bytes(),
        })
    }
}

impl Resolves for Tape {
    fn get(&self, name: &str, _reason: &str) -> Result<Option<Secret>, SecretError> {
        Ok(self.credentials.get(name).map(Secret::new))
    }
}

/// A replay keeps nothing: every replay of a tape reads the credentials it was recorded with.
impl Keeps for Tape {
    fn keep(&self, _rotated: Rotated) -> Result<(), SecretError> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TAPE: &str = r#"
        at = "2026-11-30T09:00:00Z"
        origins = ["https://calendar.example.test"]
        credentials = { PLUGIN_ICS_HOME = "https://calendar.example.test/home.ics" }

        [[answers]]
        url = "https://Calendar.example.test:443/home.ics"
        status = 200
        body = "BEGIN:VCALENDAR\nEND:VCALENDAR\n"
    "#;

    #[test]
    fn a_tape_answers_only_what_it_holds_at_its_instant() {
        let tape = Tape::parse(TAPE).expect("a tape");
        assert_eq!(tape.credentials().collect::<Vec<_>>(), ["PLUGIN_ICS_HOME"]);
        let answered = tape.send(Req::get("https://calendar.example.test/home.ics"));
        assert_eq!(
            answered.map(|resp| (resp.status, resp.body)),
            Ok((200, b"BEGIN:VCALENDAR\nEND:VCALENDAR\n".to_vec())),
            "a URL is matched as the host reprints it"
        );
        assert!(matches!(
            tape.send(Req::get("https://calendar.example.test/work.ics")),
            Err(HttpError::NotSent(_))
        ));
        assert_eq!(tape.effects().wall, Wall::At(Duration::from_hours(498_897)));
    }

    #[test]
    fn each_way_a_tape_can_be_wrong_is_refused_by_name() {
        for (from, to, refused) in [
            (
                "2026-11-30T09:00:00Z",
                "yesterday",
                TapeError::At("yesterday".to_owned()),
            ),
            (
                "https://Calendar.example.test:443/home.ics",
                "https://calendar.example.test/#home",
                TapeError::Url(1),
            ),
            (
                "BEGIN:VCALENDAR\\n",
                "BEGIN:VCALENDAR\\u0000",
                TapeError::Binary(1),
            ),
        ] {
            let text = TAPE.replace(from, to);
            assert_eq!(Tape::parse(&text), Err(refused), "{to}");
        }
        let twice = format!(
            "{TAPE}\n[[answers]]\nurl = \"https://calendar.example.test/home.ics\"\nstatus = 404\nbody = \"\"\n"
        );
        assert_eq!(Tape::parse(&twice), Err(TapeError::Twice(2)));
        assert!(matches!(
            Tape::parse(&TAPE.replace("status", "code")),
            Err(TapeError::Toml(_))
        ));
    }
}
