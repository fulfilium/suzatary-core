//! A value a tab typed for a card, sealed to the card's one-time key, so that the inbox the tab
//! replicates never holds it in the clear.
//!
//! The tab draws a fresh X25519 key for each seal, agrees a key with the card's public half, and
//! locks the value under it with [`Locked`], bound to the card's id. Only the card's private
//! half, which the box keeps until the card settles, computes that key again.

use curve25519_dalek::montgomery::MontgomeryPoint;
use sha2::{Digest, Sha256};
use suzatary_base::capability::{Entropy, Secret};
use suzatary_memory::secretary::locked_text::{FreshKey, KEY_BYTES, KeyName, Locked, Shape};
use zeroize::Zeroize as _;

use crate::secretary::inbox::ProposalId;

const AGREEMENT: &[u8] = b"suzatary card value agreement v1";

impl Shape for ProposalId {
    type Words = Secret;
    const DOMAIN: &'static [u8] = b"suzatary card value v1";

    fn print(&self) -> Vec<u8> {
        self.as_str().as_bytes().to_vec()
    }
}

/// The public half of a card's one-time key, 64 lowercase hex.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardPublic(pub(crate) [u8; KEY_BYTES]);

/// A value sealed to a card: the exchange's public key, the locked key's name and the
/// ciphertext, printed as lowercase hex.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SealedValue {
    pub(crate) ephemeral: [u8; KEY_BYTES],
    pub(crate) locked: Locked<ProposalId>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("a sealed value is lowercase hex of a public key, a key's name and a ciphertext")]
pub struct NotSealed;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("a card's public key is 64 lowercase hex")]
pub struct NotACardKey;

/// The key both halves of the exchange compute.
pub(crate) fn agreed(
    shared: [u8; KEY_BYTES],
    ephemeral: &[u8; KEY_BYTES],
    card: &CardPublic,
) -> [u8; KEY_BYTES] {
    let mut digest = Sha256::new();
    digest.update(AGREEMENT);
    digest.update(shared);
    digest.update(ephemeral);
    digest.update(card.0);
    digest.finalize().into()
}

impl CardPublic {
    #[must_use]
    pub fn print(&self) -> String {
        hex::encode(self.0)
    }

    pub fn parse(text: &str) -> Result<Self, NotACardKey> {
        let lower = text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        let bytes = hex::decode(text).map_err(|_| NotACardKey)?;
        match (lower, <[u8; KEY_BYTES]>::try_from(bytes)) {
            (true, Ok(key)) => Ok(Self(key)),
            _ => Err(NotACardKey),
        }
    }

    /// `value` sealed to this key for `card`, with a fresh exchange key drawn from `entropy`.
    pub fn seal(
        &self,
        card: &ProposalId,
        value: &Secret,
        entropy: &dyn Entropy,
    ) -> Result<SealedValue, String> {
        let mut scalar = [0; KEY_BYTES];
        entropy.fill(&mut scalar)?;
        let ephemeral = MontgomeryPoint::mul_base_clamped(scalar).to_bytes();
        let shared = MontgomeryPoint(self.0).mul_clamped(scalar).to_bytes();
        scalar.zeroize();
        let (locked, _) = Locked::lock(
            card,
            value,
            FreshKey::agreed(agreed(shared, &ephemeral, self)),
        );
        Ok(SealedValue { ephemeral, locked })
    }
}

impl SealedValue {
    #[must_use]
    pub fn print(&self) -> String {
        let mut bytes = self.ephemeral.to_vec();
        bytes.extend(hex::decode(self.locked.key().as_str()).unwrap_or_default());
        bytes.extend_from_slice(self.locked.sealed());
        hex::encode(bytes)
    }
}

impl TryFrom<String> for SealedValue {
    type Error = NotSealed;

    fn try_from(text: String) -> Result<Self, NotSealed> {
        if !text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')) {
            return Err(NotSealed);
        }
        let bytes = hex::decode(&text).map_err(|_| NotSealed)?;
        let (ephemeral, rest) = bytes.split_first_chunk::<KEY_BYTES>().ok_or(NotSealed)?;
        let (name, sealed) = rest.split_first_chunk::<KEY_BYTES>().ok_or(NotSealed)?;
        let name = KeyName::new(hex::encode(name)).map_err(|_| NotSealed)?;
        Ok(Self {
            ephemeral: *ephemeral,
            locked: Locked::read(name, sealed.to_vec()),
        })
    }
}

prodrome_data::text_literal!(
    SealedValue => SealedValue::print,
);
