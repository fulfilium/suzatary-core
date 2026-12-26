use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::{Value, json};

use super::last_word::rests_on_last_words;
use super::{propose, references};
use crate::secretary::Call;
use suzatary_base::reference::{Reference, TodoRef};
use suzatary_base::refusal::Refusal;
use suzatary_inbox::secretary::proposal::{Proposal, Reasons};
use suzatary_inbox::verb::Caught;

/// The reasons every proposal carries: why, and what it rests on.
#[derive(Deserialize, JsonSchema)]
pub struct Reasoned {
    why: String,
    sources: String,
}

impl Reasoned {
    /// The reasons, refused when either is empty.
    pub fn reasons(&self) -> Result<Reasons, Refusal> {
        Reasons::new(&self.why, references(&self.sources, "sources")?)
            .map_err(|failed| Refusal::bad_request(failed.to_string()))
    }
}

/// The reasons a binding verb gives for the card its round may make it, required only then.
#[derive(Deserialize, JsonSchema)]
pub struct IfCarded {
    #[serde(default)]
    why: Caught<Option<String>>,
    #[serde(default)]
    sources: Caught<Option<String>>,
}

impl IfCarded {
    /// The reasons of the card `what` became.
    pub fn reasons(&self, what: &str) -> Result<Reasons, Refusal> {
        let (why, sources) = (self.why.read()?, self.sources.read()?);
        Reasons::new(
            why.as_deref().unwrap_or_default(),
            references(sources.as_deref().unwrap_or_default(), "sources")?,
        )
        .map_err(|failed| {
            Refusal::bad_request(format!(
                "this round has read something that is not the owner's own words, so {what} \
                 becomes a card they tap, and a card needs its reasons: {failed}"
            ))
        })
    }
}

/// The arguments every `propose_*` verb takes beside its act.
#[derive(Deserialize, JsonSchema)]
pub(crate) struct FilingArgs {
    #[serde(flatten)]
    reasoned: Reasoned,
    serves: Option<String>,
    revises: Option<usize>,
}

impl FilingArgs {
    /// The reasons, read before anything is built, so a card without them is refused first.
    pub fn reasons(&self) -> Result<Reasons, Refusal> {
        self.reasoned.reasons()
    }

    /// The reasons of an act that rests on the owner's own words: `why`, and `round`, the round
    /// they asked in, as its one source, whatever `sources` names.
    pub fn resting_on(&self, round: Reference) -> Result<Reasons, Refusal> {
        Reasons::new(&self.reasoned.why, vec![round])
            .map_err(|failed| Refusal::bad_request(failed.to_string()))
    }

    /// File `proposal` in the inbox with these reasons.
    /// A letter is refused unless it rests on the last word of each thread it names.
    pub fn file(
        &self,
        call: &Call<'_>,
        proposal: Proposal,
        reasons: &Reasons,
    ) -> Result<Carded, Refusal> {
        let unread = match &proposal {
            Proposal::Email(_) | Proposal::Forward(_) => {
                rests_on_last_words(call.caps.mail, call.deployment.zone, reasons.sources())?
            }
            Proposal::Changes(_)
            | Proposal::Act(_)
            | Proposal::Remember(_)
            | Proposal::Decide(_) => Vec::new(),
        };
        let serves = self
            .serves
            .as_deref()
            .map(|text| {
                text.trim()
                    .parse::<TodoRef>()
                    .map_err(|failed| Refusal::bad_request(format!("serves: {failed}")))
            })
            .transpose()?;
        let index = propose(
            call.caps,
            call.chains,
            call.conversation,
            proposal,
            reasons,
            serves,
            self.revises,
        )?;
        Ok(Carded { index, unread })
    }
}

/// The card a proposal became.
pub(crate) struct Carded {
    pub index: usize,
    /// The sources whose thread did not read, each with why.
    unread: Vec<String>,
}

impl Carded {
    /// `answer`, naming the card, and saying which threads were not checked.
    pub fn said(&self, mut answer: Value) -> Value {
        answer["proposed"] = json!(self.index);
        if !self.unread.is_empty() {
            answer["unchecked"] = json!(format!(
                "filed without checking that `sources` names the last word of each thread: {}",
                self.unread.join("; ")
            ));
        }
        answer
    }
}
