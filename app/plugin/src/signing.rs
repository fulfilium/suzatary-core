//! The sign-ins of one deadline.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use suzatary_base::capability::Secret;
use suzatary_health::health::plugin::{CredentialName, Refusal};
use suzatary_services::plugin::{Admitted, Use};

use crate::Effects;

/// The tokens signed in for before a deadline, by grant: each grant signs in once.
pub(crate) struct Signing {
    deadline: Instant,
    tokens: BTreeMap<CredentialName, Secret>,
}

impl Signing {
    pub(crate) fn until(deadline: Instant) -> Self {
        Self {
            deadline,
            tokens: BTreeMap::new(),
        }
    }

    pub(crate) fn deadline(&self) -> Instant {
        self.deadline
    }

    /// The time left, refused once there is none.
    pub(crate) fn left(&self) -> Result<Duration, Refusal> {
        self.deadline
            .checked_duration_since(Instant::now())
            .ok_or(Refusal::TimedOut)
    }

    /// The token `grant` signs in for.
    pub(crate) fn token<U: Use>(
        &mut self,
        grant: &Admitted<U>,
        effects: &Effects,
    ) -> Result<Secret, Refusal> {
        if let Some(token) = self.tokens.get(grant.name()) {
            return Ok(token.clone());
        }
        let token = crate::bearer::mint(grant, effects, self.left()?)?;
        self.tokens.insert(grant.name().clone(), token.clone());
        Ok(token)
    }
}
