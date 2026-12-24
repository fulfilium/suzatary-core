use std::collections::BTreeSet;

use prodrome_data::literal::ProdromeError;
use prodrome_data::literal::codec::Literal;

use super::{DecisionId, NotADecision};

/// A decision as a writer asks for it, before its body has been through the markup door: the
/// fields a `Decided` or a `Revised` takes, trimmed, the id and links already parsed. What the
/// CLI reads from its flags, the secretary's proposal stores and the owner's tap performs.
#[derive(Debug, Clone, PartialEq, Eq, Literal)]
#[literal(crate = prodrome_data, rename = "Decide", new = Draft::stored)]
pub struct Draft {
    id: DecisionId,
    title: String,
    body: String,
    rationale: String,
    supersedes: BTreeSet<DecisionId>,
}

impl Draft {
    /// Parse one: the id and each link checked, the title, body and rationale trimmed.
    pub fn new<'s>(
        id: &str,
        title: &str,
        body: &str,
        rationale: &str,
        supersedes: impl IntoIterator<Item = &'s str>,
    ) -> Result<Self, NotADecision> {
        let id = DecisionId::new(id.trim())?;
        let supersedes = supersedes
            .into_iter()
            .map(str::trim)
            .filter(|link| !link.is_empty())
            .map(DecisionId::new)
            .collect::<Result<BTreeSet<_>, _>>()?;
        Self {
            id,
            title: title.trim().to_owned(),
            body: body.trim().to_owned(),
            rationale: rationale.trim().to_owned(),
            supersedes,
        }
        .checked()
    }

    fn checked(self) -> Result<Self, NotADecision> {
        if self.supersedes.contains(&self.id) {
            return Err(NotADecision::Itself(self.id.to_string()));
        }
        Ok(self)
    }

    /// The words were trimmed when they were written.
    fn stored(
        id: DecisionId,
        title: String,
        body: String,
        rationale: String,
        supersedes: BTreeSet<DecisionId>,
    ) -> Result<Self, ProdromeError> {
        Self {
            id,
            title,
            body,
            rationale,
            supersedes,
        }
        .checked()
        .map_err(|failed| ProdromeError::invalid(failed.to_string()))
    }

    #[must_use]
    pub fn id(&self) -> &DecisionId {
        &self.id
    }

    #[must_use]
    pub fn title(&self) -> &str {
        &self.title
    }

    /// The body as written, Typst markup not yet admitted.
    #[must_use]
    pub fn body(&self) -> &str {
        &self.body
    }

    #[must_use]
    pub fn rationale(&self) -> &str {
        &self.rationale
    }

    #[must_use]
    pub fn supersedes(&self) -> &BTreeSet<DecisionId> {
        &self.supersedes
    }
}
