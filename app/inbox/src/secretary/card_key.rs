//! A card's one-time private key: the box draws it for one card that takes a value, keeps it
//! while the card stands and destroys it when the card settles, which is what makes the values
//! sealed to it unreadable for good.

use curve25519_dalek::montgomery::MontgomeryPoint;
use suzatary_base::capability::{Entropy, Secret};
use suzatary_memory::secretary::locked_text::{KEY_BYTES, TextKey};
use zeroize::Zeroize as _;

use crate::secretary::inbox::ProposalId;
use crate::secretary::sealed_value::{CardPublic, SealedValue, agreed};

pub struct CardKey([u8; KEY_BYTES]);

impl CardKey {
    pub fn draw(entropy: &dyn Entropy) -> Result<Self, String> {
        let mut key = [0; KEY_BYTES];
        entropy.fill(&mut key)?;
        Ok(Self(key))
    }

    /// The key file's bytes, which are the key.
    #[must_use]
    pub fn read(bytes: &[u8]) -> Option<Self> {
        Some(Self(bytes.try_into().ok()?))
    }

    #[must_use]
    pub fn bytes(&self) -> &[u8; KEY_BYTES] {
        &self.0
    }

    #[must_use]
    pub fn public(&self) -> CardPublic {
        CardPublic(MontgomeryPoint::mul_base_clamped(self.0).to_bytes())
    }

    /// The value sealed for `card`, or `None` for one sealed to another key or card, or changed.
    #[must_use]
    pub fn open(&self, card: &ProposalId, sealed: &SealedValue) -> Option<Secret> {
        let shared = MontgomeryPoint(sealed.ephemeral)
            .mul_clamped(self.0)
            .to_bytes();
        let key = agreed(shared, &sealed.ephemeral, &self.public());
        let key = TextKey::parse(sealed.locked.key(), &key)?;
        sealed.locked.open(card, &key)
    }
}

impl Drop for CardKey {
    fn drop(&mut self) {
        self.0.zeroize();
    }
}

impl std::fmt::Debug for CardKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("CardKey(..)")
    }
}
