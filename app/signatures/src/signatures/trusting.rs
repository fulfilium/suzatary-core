use std::collections::BTreeSet;
use std::sync::Arc;

use prodrome_dag::sign::Registrar;
use prodrome_data::event::Actor;
use prodrome_data::sign::{PublicKey, Signed};

use super::{Keeper, Keeping, KeyStanding, Trust, Unproven, Unread};

/// The trust of every chain that keeps keys, each read under the deployment's root.
#[derive(Debug, Clone)]
pub struct Trusting(Keeping<Arc<Trust>>);

impl Trusting {
    pub fn held(chains: &Keeping<Keeper<'_>>, root: &PublicKey) -> Result<Self, Unread> {
        let roots = Registrar::Roots([root.clone()].into_iter().collect());
        Ok(Self(match chains {
            Keeping::Keyless => Keeping::Keyless,
            Keeping::Keyed(keyed) => Keeping::Keyed(keyed.try_map(|chain| {
                Trust::held(chain.store, &roots).map_err(|error| Unread {
                    chain: chain.name.clone(),
                    error,
                })
            })?),
        }))
    }

    /// Whose each key is that any of them registers, a revoked key's too: it proves what it signed before.
    #[must_use]
    pub fn keys(&self) -> BTreeSet<(Actor, PublicKey)> {
        self.0
            .iter()
            .flat_map(|trust| trust.keys())
            .filter_map(|(_, actor, key, standing)| match standing {
                KeyStanding::Trusted | KeyStanding::Revoked => Some((actor.clone(), key.clone())),
                KeyStanding::Untrusted => None,
            })
            .collect()
    }

    /// `signed` verifies and every keyed chain trusts its key for `actor`; a revocation on any
    /// keyed chain counts on all, and with no keyed chain no key is trusted.
    pub fn admits(&self, actor: &Actor, signed: &Signed) -> Result<(), Unproven> {
        match &self.0 {
            Keeping::Keyless => Err(Unproven::Untrusted {
                key: signed.key.clone(),
            }),
            Keeping::Keyed(keyed) => {
                if let Some(revoked) = self.revoked(actor, signed) {
                    return Err(revoked);
                }
                keyed
                    .iter()
                    .map(|trust| trust.admits(trust.home(), actor, signed))
                    .fold(Ok(()), Result::and)
            }
        }
    }

    /// [`Unproven::Revoked`] where any keyed chain revoked `signed`'s key for `actor`.
    #[must_use]
    pub fn revoked(&self, actor: &Actor, signed: &Signed) -> Option<Unproven> {
        self.0
            .iter()
            .find_map(|trust| match trust.admits(trust.home(), actor, signed) {
                Err(why @ Unproven::Revoked { .. }) => Some(why),
                Ok(())
                | Err(Unproven::Unsigned | Unproven::Forged | Unproven::Untrusted { .. }) => None,
            })
    }
}
