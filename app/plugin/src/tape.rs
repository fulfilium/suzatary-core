//! A tape: a recorded list of requests and their answers that stands in for the network, with the
//! instant a run over it is replayed at, the grant the run is given and, for a mailbox, the folders
//! its IMAP server holds.
//!
//! A tape is plain text, so a scan reads every byte of it: each answer's body and each message is
//! UTF-8 with no control character but a tab and a line end. A request that is not on the tape is
//! never sent. The grant is declared as an instance's `[[plugins]]` table declares it, by the same
//! code ([`Declared`]); a grant's value, like a link's, is in `credentials` under its name, and its
//! token endpoint is answered by an ordinary `[[answers]]` entry. A `[[grants]]` table with no
//! flow names a grant of the instance the tape stands for: its value is in `credentials`, the
//! token endpoint `https://login.example.test/token` is answered by the tape, and the table's
//! origin, paths and purpose hold its requests as for any grant.
//!
//! The tape's own tables are a [`World`]. The trial runs its first run three times in that world;
//! then each `[[steps]]` entry is a run in the world the steps up to it have made, so a run is a
//! world, an ask and an outcome:
//!
//! - An answer is a `status` and a `body`, or `lost = true` and neither: the network lost the
//!   answer, as the host does when one passes its answer cap, and the plugin sees the `lost`
//!   refusal. An entry with both forms or with neither is refused.
//! - `[[steps.answers]]` replaces what the network answers to a URL, from the step on, and
//!   `[[steps.folders]]` and `[[steps.arrivals]]` replace a folder under a new `uidvalidity` and
//!   add mail to one. A step's world also answers the runs after it.
//! - `items = N`, `window = N` (at most N) or `fails = "words"` says what the step's run does;
//!   none says only that it answers. At most one. A plugin's window is its own constant and the
//!   contract carries none, so `window` bounds what a run answers; it does not set the window.
//! - The host refuses a grant when the sign-in fails, and the tape says so with the token
//!   endpoint's answer (a status 400 with `{"error":"invalid_grant"}`): in the tape's own answers
//!   for a first run that fails, or in a step's for a grant that lapses between two runs.
//! - A sink's tape has a `[sink]` table, no mailbox and no step: its `object` is what the sink
//!   renders, each `[[sink.sends]]` (`method`, `url`, `headers`, `body`, `grant`) a request the
//!   host must admit and perform against the tape's answers, in order, and `refuses = "words"`
//!   says instead that the host sends nothing and its refusal says these words.
//! - A lookup's tape has a `[lookup]` table, no mailbox and no step: its `query` is what the lookup
//!   is asked, `fetches` how many fetches it makes, each admitted and answered by the tape, and
//!   each `[[lookup.items]]` (`title`, `url`, `snippet`) a hit it must answer, in order;
//!   `refuses = "words"` says instead that its answer fails with these words.
//! - At the top, `fails = "words"` says the first run fails, which narrows the trial to the laws
//!   that hold of a failure: the same failure twice, and no cursor to continue from. And
//!   `fixpoint = "last"` says the first run stops part-way: the law that a run from its own
//!   cursor learns nothing new is then asked after the last step, over everything the runs of the
//!   tape learned, not after the first run.

use std::collections::BTreeMap;
use std::num::NonZeroUsize;
use std::sync::Arc;
use std::time::Duration;

use chrono::{Datelike as _, NaiveDate};
use serde::Deserialize;
use suzatary_health::health::plugin::{ManifestError, PluginName, PluginUrl};
use suzatary_services::plugin::{Allowed, Declared, RawGrant, RawReach, RawSubmission, Reaches};

use crate::account::{
    Account, AccountError, RawAccount, RawArrival, RawAsk, RawChanges, RawReplaced,
};
use crate::looking::{Looking, RawLookup};
use crate::sinking::{RawSink, Sinking};
use crate::step::{Expect, Fixpoint, Opening, Step};
use crate::world::{Answer, World};

/// A tape, parsed: every URL on it reprinted as the host sends it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tape {
    allowed: Allowed,
    world: Arc<World>,
    opening: Opening,
    steps: Vec<Step>,
    trial: Check,
}

/// What a tape asks of its bundle beyond the runs: nothing, a sink's object or a lookup's query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Check {
    /// Runs of a source or a mailbox.
    Runs,
    /// One object to perform.
    Sink(Sinking),
    /// One query to answer.
    Lookup(Looking),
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
    /// A step that declares more than one of `items`, `window` and `fails`.
    #[error("step {0} must declare at most one of `items`, `window` and `fails`")]
    Expects(usize),
    /// A first run that is said to fail and to reach a fixpoint.
    #[error("the first run cannot fail and have a `fixpoint` too: a failure has no cursor")]
    Opening,
    /// A step with an `ask`, on a tape that has no mailbox to ask.
    #[error("step {0} asks a mailbox, and the tape has none")]
    Asks(usize),
    /// A step that changes a mailbox, on a tape that has none.
    #[error("the step changes a mailbox, and the tape has none")]
    NoMailbox,
    /// A `[sink]` table that both sends requests and refuses.
    #[error("its sink says it sends requests and that it refuses")]
    SinkOutcome,
    /// A sink's object or an expected body with a control character.
    #[error("its sink's object or an expected body is not plain text")]
    SinkBinary,
    /// A sink table beside a mailbox or a step.
    #[error("a sink tape has no mailbox and no steps")]
    SinkWith,
    /// A `[lookup]` table that both gives items and refuses.
    #[error("its lookup says it answers items and that it refuses")]
    LookupOutcome,
    /// A lookup's query or an expected hit with a control character.
    #[error("its lookup's query or an expected hit is not plain text")]
    LookupBinary,
    /// A lookup table beside a mailbox, a step or a sink.
    #[error("a lookup tape has no mailbox, no steps and no sink")]
    LookupWith,
    /// An expected request with a URL or a header the host would not send.
    #[error("sink request {0} has a URL or a header the host would not send")]
    Sent(usize),
    /// What is wrong with one step's own tables.
    #[error("in step {0}: {1}")]
    InStep(usize, Box<TapeError>),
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
    #[serde(default)]
    reaches: Reaches,
    mailbox: Option<RawAccount>,
    sink: Option<RawSink>,
    lookup: Option<RawLookup>,
    fails: Option<String>,
    fixpoint: Option<RawFixpoint>,
    #[serde(default)]
    answers: Vec<RawAnswer>,
    #[serde(default)]
    steps: Vec<RawStep>,
}

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "lowercase")]
enum RawFixpoint {
    First,
    Last,
}

/// One `[[answers]]` entry: a status and a body, or `lost = true` alone. Any other mix is no
/// variant, so the TOML parse refuses it.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum RawAnswer {
    Answered(RawAnswered),
    Lost(RawLost),
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawAnswered {
    url: String,
    status: u16,
    body: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawLost {
    url: String,
    lost: True,
}

/// The `true` of `lost = true`: `lost = false` is no answer.
#[derive(Debug, Deserialize)]
#[serde(try_from = "bool")]
struct True;

impl TryFrom<bool> for True {
    type Error = &'static str;

    fn try_from(lost: bool) -> Result<Self, Self::Error> {
        lost.then_some(Self).ok_or("`lost` can only be true")
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawStep {
    ask: Option<RawAsk>,
    items: Option<usize>,
    window: Option<NonZeroUsize>,
    fails: Option<String>,
    #[serde(default)]
    answers: Vec<RawAnswer>,
    #[serde(default)]
    folders: Vec<RawReplaced>,
    #[serde(default)]
    arrivals: Vec<RawArrival>,
}

/// Whether `text` is what a scan reads: no control character but a tab and a line end.
pub(crate) fn plain(text: &str) -> bool {
    text.chars()
        .all(|c| !c.is_control() || matches!(c, '\t' | '\n' | '\r'))
}

/// What the network answers to each URL, as the host reprints it.
fn answers(raw: Vec<RawAnswer>) -> Result<BTreeMap<String, Answer>, TapeError> {
    let mut answers = BTreeMap::new();
    for (place, answer) in raw.into_iter().enumerate() {
        let place = place + 1;
        let (url, answer) = match answer {
            RawAnswer::Answered(RawAnswered { url, status, body }) => {
                if !plain(&body) {
                    return Err(TapeError::Binary(place));
                }
                (url, Answer::Answered { status, body })
            }
            RawAnswer::Lost(RawLost { url, lost: True }) => (url, Answer::Lost),
        };
        let url = PluginUrl::parse(&url).ok_or(TapeError::Url(place))?;
        if answers.insert(url.to_string(), answer).is_some() {
            return Err(TapeError::Twice(place));
        }
    }
    Ok(answers)
}

/// The `[sink]` or `[lookup]` table of a tape, which holds no mailbox and no step: each performs
/// one thing.
fn trial(
    sink: Option<RawSink>,
    lookup: Option<RawLookup>,
    mailbox: Option<&Arc<Account>>,
    steps: &[RawStep],
) -> Result<Check, TapeError> {
    match (sink, lookup, mailbox, steps) {
        (None, None, _, _) => Ok(Check::Runs),
        (Some(sink), None, None, []) => sink.parse().map(Check::Sink),
        (None, Some(lookup), None, []) => lookup.parse().map(Check::Lookup),
        (Some(_), Some(_), _, _) | (None, Some(_), Some(_), _) | (None, Some(_), None, [_, ..]) => {
            Err(TapeError::LookupWith)
        }
        (Some(_), None, Some(_), _) | (Some(_), None, None, [_, ..]) => Err(TapeError::SinkWith),
    }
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
        let instant = chrono::DateTime::parse_from_rfc3339(&raw.at)
            .map_err(|_| TapeError::At(raw.at.clone()))?;
        let at = u64::try_from(instant.timestamp())
            .map(|seconds| Duration::new(seconds, instant.timestamp_subsec_nanos()))
            .map_err(|_| TapeError::At(raw.at.clone()))?;
        let today = NaiveDate::from_ymd_opt(instant.year(), instant.month(), instant.day())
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
            reaches: raw.reaches,
        }
        .allowed(plugin.as_str())?;
        let mailbox = raw
            .mailbox
            .map(|account| account.parse(today))
            .transpose()?
            .map(Arc::new);
        let trial = trial(raw.sink, raw.lookup, mailbox.as_ref(), &raw.steps)?;
        let opening = match (raw.fails, raw.fixpoint) {
            (None, None | Some(RawFixpoint::First)) => Opening::Answers(Fixpoint::First),
            (None, Some(RawFixpoint::Last)) => Opening::Answers(Fixpoint::Last),
            (Some(words), None) => Opening::Fails(words),
            (Some(_), Some(_)) => return Err(TapeError::Opening),
        };
        let mut world = Arc::new(World {
            at,
            credentials: Arc::new(raw.credentials),
            answers: answers(raw.answers)?,
            mailbox,
        });
        let base = Arc::clone(&world);
        let mut steps = Vec::new();
        for (place, step) in raw.steps.into_iter().enumerate() {
            let place = place + 1;
            let in_step = |error: TapeError| TapeError::InStep(place, Box::new(error));
            let expect = match (step.items, step.window, step.fails) {
                (None, None, None) => Expect::Answers,
                (Some(items), None, None) => Expect::Items(items),
                (None, Some(window), None) => Expect::Window(window),
                (None, None, Some(words)) => Expect::Fails(words),
                _ => return Err(TapeError::Expects(place)),
            };
            let ask = match (step.ask, &world.mailbox) {
                (Some(ask), Some(_)) => Some(ask.parse()?),
                (Some(_), None) => return Err(TapeError::Asks(place)),
                (None, _) => None,
            };
            let changes = RawChanges {
                folders: step.folders,
                arrivals: step.arrivals,
            };
            let mailbox = match (&world.mailbox, changes.is_empty()) {
                (Some(account), false) => {
                    let amended = account
                        .amended(changes, today)
                        .map_err(|error| in_step(error.into()))?;
                    Some(Arc::new(amended))
                }
                (Some(account), true) => Some(Arc::clone(account)),
                (None, true) => None,
                (None, false) => return Err(in_step(TapeError::NoMailbox)),
            };
            let mut answered = world.answers.clone();
            answered.extend(answers(step.answers).map_err(in_step)?);
            world = Arc::new(World {
                answers: answered,
                mailbox,
                ..World::clone(&world)
            });
            steps.push(Step {
                ask,
                expect,
                world: Arc::clone(&world),
            });
        }
        Ok(Self {
            allowed,
            world: base,
            opening,
            steps,
            trial,
        })
    }

    /// What the run is allowed.
    #[must_use]
    pub fn allowed(&self) -> &Allowed {
        &self.allowed
    }

    /// The world of the trial, before any step changes it.
    #[must_use]
    pub fn world(&self) -> &Arc<World> {
        &self.world
    }

    /// What the tape says of its first run.
    #[must_use]
    pub fn opening(&self) -> &Opening {
        &self.opening
    }

    /// The runs the tape scripts after its trial.
    #[must_use]
    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    /// What the tape asks of its bundle beyond the runs.
    #[must_use]
    pub(crate) fn trial(&self) -> &Check {
        &self.trial
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Ask, Wall};
    use suzatary_io_access::http::{Http, HttpError, Req};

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
        let tape = parse(TAPE).expect("a tape");
        let world = tape.world();
        assert!(tape.allowed().declared("PLUGIN_ICS_HOME").is_some());
        let answered = world.send(Req::get("https://calendar.example.test/home.ics"));
        assert_eq!(
            answered.map(|resp| (resp.status, resp.body)),
            Ok((200, b"BEGIN:VCALENDAR\nEND:VCALENDAR\n".to_vec())),
            "a URL is matched as the host reprints it"
        );
        assert!(matches!(
            world.send(Req::get("https://calendar.example.test/work.ics")),
            Err(HttpError::NotSent(_))
        ));
        assert_eq!(
            world.effects().wall,
            Wall::At(Duration::from_hours(498_897))
        );
    }

    #[test]
    fn a_lost_answer_gives_the_plugin_the_lost_refusal() {
        let tape = parse(&TAPE.replace(
            "status = 200\n        body = \"BEGIN:VCALENDAR\\nEND:VCALENDAR\\n\"",
            "lost = true",
        ))
        .expect("a tape with a lost answer");
        let failed = tape
            .world()
            .send(Req::get("https://calendar.example.test/home.ics"))
            .expect_err("a lost answer");
        assert_eq!(
            crate::run::unanswered(&failed),
            suzatary_health::health::plugin::Refusal::Lost
        );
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
        let lost = |fields: &str| {
            TAPE.replace(
                "status = 200\n        body = \"BEGIN:VCALENDAR\\nEND:VCALENDAR\\n\"",
                fields,
            )
        };
        for fields in [
            "lost = true\n        status = 200",
            "lost = true\n        body = \"\"",
            "lost = false",
            "status = 200",
        ] {
            assert!(
                matches!(parse(&lost(fields)), Err(TapeError::Toml(_))),
                "{fields}"
            );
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
        flow = { kind = "device-code", token = "https://login.example.test/token", device = "https://login.example.test/devicecode", client-id = "client", scope = "imap" }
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
        let account = tape.world().mailbox().expect("a mailbox");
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

    /// A step's answers replace the tape's from that step on and leave the trial's world as it
    /// was, a step that changes nothing shares the world before it, and a world a run reads is
    /// the one its step names.
    #[test]
    fn a_step_changes_what_the_network_answers_from_its_run_on() {
        let text = format!(
            "{TAPE}\n[[steps]]\nitems = 1\n\n[[steps]]\nfails = \"x\"\n\
             [[steps.answers]]\nurl = \"https://calendar.example.test/home.ics\"\n\
             status = 410\nbody = \"gone\"\n\n[[steps]]\n"
        );
        let tape = parse(&text).expect("a tape of three steps");
        let status = |world: &Arc<World>| {
            world
                .send(Req::get("https://calendar.example.test/home.ics"))
                .map(|resp| resp.status)
        };
        let [first, second, third] = tape.steps() else {
            panic!("three steps")
        };
        assert_eq!(
            status(tape.world()),
            Ok(200),
            "the trial's world is the tape's"
        );
        assert_eq!(status(&first.world), Ok(200));
        assert_eq!(status(&second.world), Ok(410));
        assert_eq!(
            status(&third.world),
            Ok(410),
            "a change holds for the runs after it"
        );
        assert_eq!(
            third.expect,
            Expect::Answers,
            "a step that says nothing only answers"
        );
    }

    /// Each way the tables a step or the first run add can be wrong is refused by name and place.
    #[test]
    fn each_way_a_step_or_the_first_run_can_be_wrong_is_refused_by_name() {
        let step = |tables: &str| format!("{MAIL}\n[[steps]]\n{tables}");
        let refuses = |text: String| parse(&text).expect_err("a refused tape");
        for (tables, refused) in [
            (
                "[[steps.answers]]\nurl = \"https://login.example.test/#t\"\nstatus = 200\nbody = \"\"\n",
                TapeError::InStep(3, Box::new(TapeError::Url(1))),
            ),
            (
                "[[steps.answers]]\nurl = \"https://login.example.test/t\"\nstatus = 200\nbody = \"\"\n\
                 [[steps.answers]]\nurl = \"https://login.example.test/t\"\nstatus = 200\nbody = \"\"\n",
                TapeError::InStep(3, Box::new(TapeError::Twice(2))),
            ),
            ("window = 2\nitems = 2\n", TapeError::Expects(3)),
            (
                "[[steps.folders]]\nname = \"Other\"\nuidvalidity = 2\n",
                TapeError::InStep(3, Box::new(TapeError::Mailbox(AccountError::Replaced(1)))),
            ),
            (
                "[[steps.arrivals]]\nfolder = \"Other\"\nraw = \"x\"\n",
                TapeError::InStep(3, Box::new(TapeError::Mailbox(AccountError::Arrived(1)))),
            ),
        ] {
            assert_eq!(refuses(step(tables)), refused, "{tables}");
        }
        let bare = |tables: &str| format!("{TAPE}\n[[steps]]\n{tables}");
        assert_eq!(
            refuses(bare(
                "[[steps.arrivals]]\nfolder = \"INBOX\"\nraw = \"x\"\n"
            )),
            TapeError::InStep(1, Box::new(TapeError::NoMailbox))
        );
        assert!(matches!(refuses(bare("window = 0\n")), TapeError::Toml(_)));
        let first = |words: &str| format!("{words}\n{TAPE}");
        assert_eq!(
            refuses(first("fails = \"x\"\nfixpoint = \"last\"")),
            TapeError::Opening
        );
        assert!(matches!(
            refuses(first("fixpoint = \"never\"")),
            TapeError::Toml(_)
        ));
        assert_eq!(
            parse(&first("fixpoint = \"last\"")).map(|tape| tape.opening().clone()),
            Ok(Opening::Answers(Fixpoint::Last))
        );
        assert_eq!(
            parse(&first("fails = \"lapsed\"")).map(|tape| tape.opening().clone()),
            Ok(Opening::Fails("lapsed".to_owned()))
        );
        let moved = parse(&step(
            "window = 3\n[[steps.folders]]\nname = \"INBOX\"\nuidvalidity = 2\n\
             [[steps.arrivals]]\nfolder = \"INBOX\"\nraw = \"Subject: two\\r\\n\\r\\nhi\\r\\n\"\n",
        ))
        .expect("a step that bounds a run and changes the mailbox");
        assert_eq!(
            moved.steps()[2].expect,
            Expect::Window(NonZeroUsize::new(3).expect("a window"))
        );
        assert_ne!(moved.steps()[2].world, *moved.world());
    }
}
