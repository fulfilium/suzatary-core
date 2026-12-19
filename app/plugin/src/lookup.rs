//! A `lookup`: `ask` of one query in a fresh instance, and the bounds its answer meets.

use std::sync::Arc;

use suzatary_health::health::plugin::Said;
use suzatary_services::plugin::Allowed;

use crate::call::{Call, Mail, lookup};
use crate::host::{Fresh, in_time, stopped};
use crate::{Budget, Effects, Run, RunError};

/// The most hits one answer holds.
pub const MAX_HITS: usize = 10;

/// The most bytes one hit may be, its three fields together.
pub const MAX_HIT: usize = 64 * 1024;

/// One page a lookup found. A tape's `[[lookup.items]]` reads into it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Hit {
    pub title: String,
    /// `http` or `https`.
    pub url: String,
    pub snippet: String,
}

/// An answer that met the bounds: at most [`MAX_HITS`] hits, none past [`MAX_HIT`], each at an
/// `http` or `https` URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hits(Vec<Hit>);

impl Hits {
    /// The hits, in the order the plugin gave them.
    #[must_use]
    pub fn as_slice(&self) -> &[Hit] {
        &self.0
    }

    /// Hold `hits` to the bounds.
    ///
    /// # Errors
    /// The first bound the answer breaks, as [`Refused`].
    pub fn admit(hits: Vec<Hit>) -> Result<Self, Refused> {
        if hits.len() > MAX_HITS {
            return Err(Refused::TooMany(hits.len()));
        }
        for hit in &hits {
            let bytes = hit.title.len() + hit.url.len() + hit.snippet.len();
            if bytes > MAX_HIT {
                return Err(Refused::TooLarge(bytes));
            }
            if !["http://", "https://"]
                .iter()
                .any(|scheme| hit.url.starts_with(scheme))
            {
                return Err(Refused::NotHttp(Said::clip(&hit.url)));
            }
        }
        Ok(Self(hits))
    }
}

/// Why an answer broke a bound.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Refused {
    #[error("{0} hits, and an answer holds at most {MAX_HITS}")]
    TooMany(usize),
    #[error("a hit of {0} bytes is larger than this host reads")]
    TooLarge(usize),
    #[error("{0:?} is not an http or https URL")]
    NotHttp(Said),
}

/// Why a question got no answer.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Unasked {
    /// The call ended without an answer.
    #[error(transparent)]
    Run(#[from] RunError),
    /// The answer broke a bound.
    #[error("the answer is refused: {0}")]
    Refused(#[from] Refused),
}

/// A `lookup` component, loaded.
pub struct Lookup {
    allowed: Arc<Allowed>,
    pre: lookup::LookupPre<Call>,
    budget: Budget,
}

impl Lookup {
    pub(crate) fn new(allowed: Allowed, pre: lookup::LookupPre<Call>, budget: Budget) -> Self {
        Self {
            allowed: Arc::new(allowed),
            pre,
            budget,
        }
    }

    /// What the plugin is allowed.
    #[must_use]
    pub fn allowed(&self) -> &Allowed {
        &self.allowed
    }

    /// The hits the plugin gives for `query`, unchecked, in a fresh store under the host's
    /// [`Budget`]. The answer is kept nowhere.
    #[must_use]
    pub(crate) fn run(&self, effects: &Effects, query: &str) -> Run<Vec<Hit>> {
        let mut call = Fresh::new(
            self.pre.engine(),
            &self.allowed,
            effects,
            self.budget,
            Mail::Closed,
        );
        let result = self.call(&mut call.store, query);
        call.end(result).0
    }

    fn call(&self, store: &mut wasmtime::Store<Call>, query: &str) -> Result<Vec<Hit>, RunError> {
        let instance = self
            .pre
            .instantiate(&mut *store)
            .map_err(|e| stopped(store, &e, RunError::Instantiate))?;
        let answer = instance
            .suzatary_plugin_ask()
            .call_ask(&mut *store, query)
            .map_err(|e| stopped(store, &e, RunError::Trapped))?;
        in_time(store)?;
        answer
            .map(|hits| {
                hits.into_iter()
                    .map(|hit| Hit {
                        title: hit.title,
                        url: hit.url,
                        snippet: hit.snippet,
                    })
                    .collect()
            })
            .map_err(|said| RunError::Plugin(Said::clip(said)))
    }

    /// Ask `query` and hold the answer to its bounds.
    ///
    /// # Errors
    /// [`Unasked::Run`] when the plugin does not answer, [`Unasked::Refused`] when its answer
    /// breaks a bound.
    pub fn ask(&self, effects: &Effects, query: &str) -> Result<Hits, Unasked> {
        Ok(Hits::admit(self.run(effects, query).result?)?)
    }
}
