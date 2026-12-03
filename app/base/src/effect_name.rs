//! The name of the one effect in the world that a proposal asks for.

use sha2::Digest as _;

/// How many hex digits an [`EffectName`] holds.
const DIGITS: usize = 32;

/// The name a sink gives the effect a proposal asks for: `e` and 32 lowercase hex digits of
/// SHA-256 over the proposal's id. It is a function of the proposal alone, so the same proposal
/// performed again, in any run or process, names the same effect, and the sink's input can be
/// read for it. Every character is a lowercase letter or a digit up to `v`, so the name is a
/// Message-ID's local part, a git branch's word and a Google Calendar event id as it stands.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EffectName(String);

impl EffectName {
    /// The name of the effect the proposal whose id is `proposal` asks for.
    #[must_use]
    pub fn of_proposal(proposal: &str) -> Self {
        let digest = sha2::Sha256::new()
            .chain_update(b"suzatary effect\0")
            .chain_update(proposal.as_bytes())
            .finalize();
        Self(format!("e{}", &hex::encode(digest)[..DIGITS]))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The name's first `digits` hex digits, for a sink whose name is shorter.
    #[must_use]
    pub fn digits(&self, digits: usize) -> &str {
        &self.0[1..=digits.min(DIGITS)]
    }
}

impl std::fmt::Display for EffectName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}
