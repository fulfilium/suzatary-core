//! A line written again under a new head and shape, for `migrate-stores` alone: the slot's seal
//! binds the line's head, so each slot is opened, sealed again under a fresh key, and the old key
//! left to be destroyed once the rewrite has placed the new line.

use super::{Carried, Entropy, KeyName, LineEvent, LineShape, NotALine, Scrubbed, TextKey, locked};

/// A line written again, with what its new seals replace.
pub(crate) struct Restated {
    pub line: LineEvent,
    /// The keys of the new seals, to be kept before the line is placed.
    pub fresh: Vec<TextKey>,
    /// The slot and the key of each seal the new line replaces.
    pub replaced: Vec<(usize, KeyName)>,
    /// How many slots stay as stored, since no held key opens them or the current rules' door
    /// refuses their words.
    pub kept: usize,
}

impl LineEvent {
    /// The line with `carried` and `shape`, each slot whose words `keys` opens sealed again under
    /// a fresh key from `entropy` and bound to the new head; any other slot as it is stored, a
    /// husk's dropped slot among them.
    pub(crate) fn restated(
        &self,
        carried: Carried,
        shape: LineShape,
        keys: &dyn Fn(&KeyName) -> Option<TextKey>,
        entropy: &dyn Entropy,
    ) -> Result<Restated, NotALine> {
        let mut line = Self {
            carried,
            shape,
            words: Vec::new(),
            ..self.clone()
        };
        let mut restated = Restated {
            line: self.clone(),
            fresh: Vec::new(),
            replaced: Vec::new(),
            kept: 0,
        };
        for (slot, sealed) in self.words.iter().enumerate() {
            let opened = keys(sealed.seal.key())
                .and_then(|key| self.unscrubbed(slot, &key))
                .and_then(|words| Scrubbed::of(&words).ok());
            if let Some(words) = opened {
                let (again, opens) = locked(&line, slot, &words, entropy)?;
                line.words.push(again);
                restated.fresh.push(opens);
                restated.replaced.push((slot, sealed.seal.key().clone()));
            } else {
                line.words.push(sealed.clone());
                restated.kept += 1;
            }
        }
        restated.line = line;
        Ok(restated)
    }
}

impl LineEvent {
    /// The line with `shape`, its head and its seals as they are.
    pub(crate) fn reshaped(&self, shape: LineShape) -> Self {
        Self {
            shape,
            ..self.clone()
        }
    }
}
