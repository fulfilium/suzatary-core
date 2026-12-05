//! The headers of an admitted request: each one the plugin's manifest declares, once.

use suzatary_health::health::plugin::{HeaderName, Refusal, Said, printable};

use super::Allowed;

/// Headers a plugin asked to send, held to what `allowed` declares.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Headers(Vec<(HeaderName, String)>);

impl Headers {
    /// # Errors
    /// [`Refusal::HeaderNotDeclared`] for a name `allowed` does not declare (a forbidden name is
    /// never declared), [`Refusal::BadHeaderValue`] for a value that is not one printable line,
    /// and [`Refusal::HeaderTwice`] for a name sent twice.
    pub fn admit(allowed: &Allowed, asked: Vec<(String, String)>) -> Result<Self, Refusal> {
        let mut admitted: Vec<(HeaderName, String)> = Vec::with_capacity(asked.len());
        for (name, value) in asked {
            let declared = HeaderName::parse(&name)
                .ok()
                .filter(|declared| allowed.sends(declared))
                .ok_or_else(|| Refusal::HeaderNotDeclared(Said::clip(name)))?;
            if !printable(&value) {
                return Err(Refusal::BadHeaderValue(declared));
            }
            if admitted.iter().any(|(sent, _)| *sent == declared) {
                return Err(Refusal::HeaderTwice(declared));
            }
            admitted.push((declared, value));
        }
        Ok(Self(admitted))
    }

    /// Each header, name and value, in the order the plugin gave them.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0
            .iter()
            .map(|(name, value)| (name.as_str(), value.as_str()))
    }
}
