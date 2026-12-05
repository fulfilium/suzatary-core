use suzatary_base::capability::Secret;
use suzatary_health::health::plugin::CredentialName;
use suzatary_io_access::secrets::{Resolves, SecretError, Secretspec};

/// A grant's new stored value, holding the refresh token its own token endpoint returned in
/// place of the one it was sent. Only the host's mint makes one, for the grant it is minting, so
/// a holder can write nothing but that value under that name.
#[derive(Debug)]
pub struct Rotated {
    name: CredentialName,
    value: Secret,
}

impl Rotated {
    pub(crate) fn new(name: CredentialName, value: Secret) -> Self {
        Self { name, value }
    }

    #[must_use]
    pub fn name(&self) -> &CredentialName {
        &self.name
    }

    /// The value, for the secret store alone.
    #[must_use]
    pub fn value(&self) -> &Secret {
        &self.value
    }
}

/// The secret store a run reads, and the one write it may make: a [`Rotated`] value.
pub trait Keeps: Resolves {
    /// Replace the value under `rotated`'s name with its value.
    ///
    /// # Errors
    /// The store could not take the write. The old value stays.
    fn keep(&self, rotated: Rotated) -> Result<(), SecretError>;
}

impl Keeps for Secretspec {
    fn keep(&self, rotated: Rotated) -> Result<(), SecretError> {
        let reason = format!("{}: the rotated refresh token of a grant", rotated.name);
        self.set(rotated.name.as_str(), &rotated.value, &reason)
    }
}
