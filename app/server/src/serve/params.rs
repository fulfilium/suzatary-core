//! A route's parameters, parsed once out of its path and query string.

use std::collections::HashMap;

use axum::extract::RawPathParams;
use suzatary_base::refusal::Refusal;

use super::Chained;

/// A route's typed parameters.
pub(crate) trait Params: Sized + Send + 'static {
    fn parse(asked: &Asked, chain: &Chained) -> Result<Self, Refusal>;

    /// What a request's record keeps of its target: all of it, unless the target names what a
    /// pushed record must not hold, since a name recomputed from a guess would test a secret.
    fn recorded(target: &str) -> String {
        target.to_owned()
    }
}

impl Params for () {
    fn parse(_: &Asked, _: &Chained) -> Result<Self, Refusal> {
        Ok(())
    }
}

/// A request's path segments and query string, as text.
pub(crate) struct Asked {
    segments: Vec<(String, String)>,
    query: HashMap<String, String>,
    agent: Option<String>,
}

impl Asked {
    #[must_use]
    pub(crate) fn of(
        segments: &RawPathParams,
        query: HashMap<String, String>,
        agent: Option<&str>,
    ) -> Self {
        Self {
            segments: segments
                .iter()
                .map(|(name, value)| (name.to_owned(), value.to_owned()))
                .collect(),
            query,
            agent: agent.map(str::to_owned),
        }
    }

    /// The chain a path named; absent on a bare path, which means the first chain.
    #[must_use]
    pub(crate) fn chain(&self) -> Option<&str> {
        self.segments
            .iter()
            .find(|(name, _)| name == "chain")
            .map(|(_, value)| value.as_str())
    }

    /// [`Refusal::internal`] when the pattern has no such segment, since tables get edited.
    pub(crate) fn segment(&self, key: &str) -> Result<&str, Refusal> {
        self.segments
            .iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
            .ok_or_else(|| Refusal::internal(format!("this route matched without a {key} segment")))
    }

    /// The request's `User-Agent`, when it sent one as text.
    #[must_use]
    pub(crate) fn agent(&self) -> Option<&str> {
        self.agent.as_deref()
    }

    #[must_use]
    pub(crate) fn query(&self, key: &str) -> Option<&str> {
        self.query.get(key).map(String::as_str)
    }
}
