//! A tape: a recorded list of requests and their answers that stands in for the network, with the
//! instant a run over it is replayed at, the grant the run is given and, for a mailbox, the folders
//! its IMAP server holds.
//!
//! A tape is plain text, so a scan reads every byte of it: each answer's body and each message is
//! UTF-8 with no control character but a tab and a line end. A request that is not on the tape is
//! never sent. The grant is declared as an instance's `[[plugins]]` table declares it, by the same
//! code ([`Declared`]); a grant's value, like a link's, is in `credentials` under its name, and its
//! token endpoint is answered by an ordinary `[[answers]]` entry.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use serde::Deserialize;
use suzatary_base::capability::Secret;
use suzatary_health::health::plugin::{ManifestError, PluginName, PluginUrl};
use suzatary_io_access::http::{Http, HttpError, Req, Resp};
use suzatary_io_access::secrets::{Resolves, SecretError};
use suzatary_services::plugin::{Allowed, Declared, RawGrant, RawReach, RawSubmission};

use crate::account::{Account, AccountError, RawAccount, RawAsk};
use crate::step::{Expect, Step};
use crate::{Effects, Keeps, Rotated, Wall};

/// A tape, parsed: every URL on it reprinted as the host sends it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tape {
    at: Duration,
    allowed: Allowed,
    credentials: BTreeMap<String, String>,
    answers: BTreeMap<String, (u16, String)>,
    mailbox: Option<Arc<Account>>,
    steps: Vec<Step>,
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
    /// A grant, an origin, a header or a server the manifest's own tables would refuse.
    #[error("its grant is refused: {0}")]
    Grant(#[from] ManifestError),
    /// A `[mailbox]` table that is not one.
    #[error("its mailbox is refused: {0}")]
    Mailbox(#[from] AccountError),
    /// A URL that is not one the host sends.
    #[error("answer {0} has a URL the host would not send")]
    Url(usize),
    /// Two answers for one request.
    #[error("answer {0} answers a request an earlier answer answers")]
    Twice(usize),
    /// A body with a control character, which a scan cannot read as text.
    #[error("answer {0} has a body that is not plain text")]
    Binary(usize),
    /// A step that declares neither `items` nor `fails`, or both.
    #[error("step {0} must declare exactly one of `items` and `fails`")]
    Expects(usize),
    /// A step with an `ask`, on a tape that has no mailbox to ask.
    #[error("step {0} asks a mailbox, and the tape has none")]
    Asks(usize),
}

/// The tape as its file spells it.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    at: String,
    #[serde(default)]
    origins: Vec<String>,
    #[serde(default)]
    reach: Vec<RawReach>,
    #[serde(default)]
    headers: Vec<String>,
    #[serde(default)]
    servers: Vec<String>,
    #[serde(default)]
    credentials: BTreeMap<String, String>,
    #[serde(default)]
    grants: Vec<RawGrant>,
    submission: Option<RawSubmission>,
    mailbox: Option<RawAccount>,
    #[serde(default)]
    answers: Vec<RawAnswer>,
    #[serde(default)]
    steps: Vec<RawStep>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawAnswer {
    url: String,
    status: u16,
    body: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawStep {
    ask: Option<RawAsk>,
    items: Option<usize>,
    fails: Option<String>,
}

/// Whether `text` is what a scan reads: no control character but a tab and a line end.
pub(crate) fn plain(text: &str) -> bool {
    text.chars()
        .all(|c| !c.is_control() || matches!(c, '\t' | '\n' | '\r'))
}

impl Tape {
    /// Parse a tape's text, for the bundle `plugin`: its grant is declared as that plugin's
    /// manifest would.
    ///
    /// # Errors
    /// Each [`TapeError`]: the grammar, the instant, the grant, a URL, a request answered twice,
    /// a binary body, a mailbox, a step.
    pub fn parse(plugin: &PluginName, text: &str) -> Result<Self, TapeError> {
        let raw: Raw = toml::from_str(text).map_err(|e| TapeError::Toml(e.message().to_owned()))?;
        let at = chrono::DateTime::parse_from_rfc3339(&raw.at)
            .ok()
            .and_then(|at| {
                let seconds = u64::try_from(at.timestamp()).ok()?;
                Some(Duration::new(seconds, at.timestamp_subsec_nanos()))
            })
            .ok_or_else(|| TapeError::At(raw.at.clone()))?;
        let links = raw
            .credentials
            .keys()
            .filter(|name| raw.grants.iter().all(|grant| !grant.owns(name)))
            .cloned()
            .collect();
        let allowed = Declared {
            origins: raw.origins,
            reach: raw.reach,
            headers: raw.headers,
            servers: raw.servers,
            credentials: links,
            grants: raw.grants,
            submission: raw.submission,
        }
        .allowed(plugin.as_str())?;
        let mut answers = BTreeMap::new();
        for (place, answer) in raw.answers.into_iter().enumerate() {
            let place = place + 1;
            let url = PluginUrl::parse(&answer.url).ok_or(TapeError::Url(place))?;
            if !plain(&answer.body) {
                return Err(TapeError::Binary(place));
            }
            if answers
                .insert(url.to_string(), (answer.status, answer.body))
                .is_some()
            {
                return Err(TapeError::Twice(place));
            }
        }
        let mailbox = raw
            .mailbox
            .map(RawAccount::parse)
            .transpose()?
            .map(Arc::new);
        let mut steps = Vec::new();
        for (place, step) in raw.steps.into_iter().enumerate() {
            let place = place + 1;
            let expect = match (step.items, step.fails) {
                (Some(items), None) => Expect::Items(items),
                (None, Some(words)) => Expect::Fails(words),
                (Some(_), Some(_)) | (None, None) => return Err(TapeError::Expects(place)),
            };
            let ask = match (step.ask, &mailbox) {
                (Some(ask), Some(_)) => Some(ask.parse()?),
                (Some(_), None) => return Err(TapeError::Asks(place)),
                (None, _) => None,
            };
            steps.push(Step { ask, expect });
        }
        Ok(Self {
            at,
            allowed,
            credentials: raw.credentials,
            answers,
            mailbox,
            steps,
        })
    }

    /// What the run is allowed.
    #[must_use]
    pub fn allowed(&self) -> &Allowed {
        &self.allowed
    }

    /// The account of a tape for a mailbox.
    #[must_use]
    pub fn mailbox(&self) -> Option<&Arc<Account>> {
        self.mailbox.as_ref()
    }

    /// The runs the tape scripts after its trial.
    #[must_use]
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    /// What a run over this tape reaches: the tape for the network and the secret store, and a
    /// wall clock stopped at its `at`.
    #[must_use]
    pub fn effects(self: &Arc<Self>) -> Effects {
        Effects {
            http: Arc::clone(self) as Arc<dyn Http>,
            secrets: Arc::clone(self) as Arc<_>,
            wall: Wall::At(self.at),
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
    use crate::Ask;

    const TAPE: &str = r#"
        at = "2026-11-30T09:00:00Z"
        origins = ["https://calendar.example.test"]
        credentials = { PLUGIN_ICS_HOME = "https://calendar.example.test/home.ics" }

        [[answers]]
        url = "https://Calendar.example.test:443/home.ics"
        status = 200
        body = "BEGIN:VCALENDAR\nEND:VCALENDAR\n"
    "#;

    fn plugin() -> PluginName {
        PluginName::parse("ics").expect("a plugin name")
    }

    fn parse(text: &str) -> Result<Tape, TapeError> {
        Tape::parse(&plugin(), text)
    }

    #[test]
    fn a_tape_answers_only_what_it_holds_at_its_instant() {
        let tape = Arc::new(parse(TAPE).expect("a tape"));
        assert!(tape.allowed().declared("PLUGIN_ICS_HOME").is_some());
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
            assert_eq!(parse(&text), Err(refused), "{to}");
        }
        let twice = format!(
            "{TAPE}\n[[answers]]\nurl = \"https://calendar.example.test/home.ics\"\nstatus = 404\nbody = \"\"\n"
        );
        assert_eq!(parse(&twice), Err(TapeError::Twice(2)));
        assert!(matches!(
            parse(&TAPE.replace("status", "code")),
            Err(TapeError::Toml(_))
        ));
    }

    /// A tape for a mailbox over a device-code grant, with a script of two runs.
    const MAIL: &str = r#"
        at = "2026-11-30T09:00:00Z"
        servers = ["imap.example.test:993"]
        origins = ["https://login.example.test"]
        headers = ["Accept"]
        credentials = { PLUGIN_ICS_MAIL = "refresh-token" }

        [[grants]]
        name = "PLUGIN_ICS_MAIL"
        flow = { kind = "device-code", token = "https://login.example.test/token", client-id = "client", scope = "imap" }
        purpose = ["read"]
        server = "imap.example.test:993"

        [mailbox]
        user = "ada@example.test"
        ask = { routine = "2026-11-23" }

        [[mailbox.folders]]
        name = "INBOX"
        role = "inbox"
        messages = ["Subject: one\r\n\r\nhello\r\n"]

        [[answers]]
        url = "https://login.example.test/token"
        status = 200
        body = '{"access_token":"bearer"}'

        [[steps]]
        items = 1

        [[steps]]
        ask = "junk"
        fails = "no folder"
    "#;

    #[test]
    fn a_tape_declares_a_grant_a_mailbox_and_steps_as_the_manifest_does() {
        let tape = parse(MAIL).expect("a mailbox tape");
        assert!(
            tape.allowed().granted("PLUGIN_ICS_MAIL").is_some(),
            "the grant is a grant, and its value is no link"
        );
        assert_eq!(tape.steps().len(), 2);
        let account = tape.mailbox().expect("a mailbox");
        assert_eq!(
            account.ask(),
            &Ask::Routine(chrono::NaiveDate::from_ymd_opt(2026, 11, 23).expect("a day"))
        );
        for (from, to, refused) in [
            (
                "PLUGIN_ICS_MAIL\"\n        flow",
                "OTHER_MAIL\"\n        flow",
                "name",
            ),
            (
                "server = \"imap.example.test:993\"\n\n        [mailbox]",
                "server = \"imap.other.test:993\"\n\n        [mailbox]",
                "place",
            ),
            ("2026-11-23", "last week", "day"),
            ("role = \"inbox\"", "role = \"sent\"", "role"),
            ("hello\\r\\n", "hello\\u0000", "binary"),
            ("items = 1", "items = 1\n        fails = \"x\"", "both"),
            ("fails = \"no folder\"", "", "neither"),
        ] {
            let text = MAIL.replace(from, to);
            assert!(parse(&text).is_err(), "{refused}");
        }
        let asks = parse(&TAPE.replace(
            "[[answers]]",
            "[[steps]]\nask = \"junk\"\nitems = 1\n\n[[answers]]",
        ));
        assert_eq!(asks, Err(TapeError::Asks(1)));
    }

    #[test]
    fn a_client_flow_grant_lends_no_client_name_as_a_link() {
        let text = r#"
            at = "2026-11-30T09:00:00Z"
            origins = ["https://api.example.test"]
            credentials = { PLUGIN_ICS_CODE = "code", PLUGIN_ICS_CLIENT_ID = "id", PLUGIN_ICS_CLIENT_SECRET = "secret" }

            [[grants]]
            name = "PLUGIN_ICS_CODE"
            purpose = ["read"]
            parts = ["events"]
            origin = "https://api.example.test"
            paths = ["/v1/"]
            [grants.flow]
            kind = "auth-code"
            authorize = "https://auth.example.test/authorize"
            token = "https://auth.example.test/token"
            client-id = "PLUGIN_ICS_CLIENT_ID"
            client-secret = "PLUGIN_ICS_CLIENT_SECRET"
            [[grants.flow.parts]]
            name = "events"
            sentence = "its events"
            scopes = ["https://api.example.test/events"]
        "#;
        let tape = parse(text).expect("a client-flow tape");
        assert!(tape.allowed().granted("PLUGIN_ICS_CODE").is_some());
        assert_eq!(tape.allowed().credentials().count(), 0);
    }
}
