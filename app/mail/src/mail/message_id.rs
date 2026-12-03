//! A message's `Message-ID`, minted from what names the send.

use suzatary_base::effect_name::EffectName;

use super::address::EmailAddress;

/// What a message's `Message-ID` is minted from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Named {
    /// A tapped proposal's effect: the same proposal mints the same id, so its account's Sent
    /// can be read for it.
    Effect(EffectName),
    /// A command typed at a terminal, named by its instant and its process. Nothing looks for
    /// it again, so it needs no name a second run would mint.
    Typed {
        at: chrono::DateTime<chrono::Utc>,
        process: u32,
    },
}

/// A bare `Message-ID`, `local@domain`, whose domain is the sender's so a bounce is traceable to
/// it; the transport brackets it on the wire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MessageId(String);

impl MessageId {
    #[must_use]
    pub fn of(named: &Named, sender: &EmailAddress) -> Self {
        let local = match named {
            Named::Effect(effect) => effect.as_str().to_owned(),
            Named::Typed { at, process } => format!(
                "{}.{}.{process}",
                at.format("%Y%m%d%H%M%S"),
                at.timestamp_subsec_nanos()
            ),
        };
        Self(format!("{local}@{}", sender.domain()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mail::send::{Composed, Outgoing, build_mime};

    #[test]
    fn a_proposals_name_is_the_message_id_on_the_wire() {
        let out = Outgoing::new(Composed {
            sender: "her@example.test".to_owned(),
            to: vec!["him@example.test".to_owned()],
            subject: "The notice".to_owned(),
            body: "One line.".to_owned(),
            ..Composed::default()
        })
        .expect("a sendable message");
        let effect = EffectName::of_proposal("p0123456789abcdef0123456789abcdef");
        let id = MessageId::of(&Named::Effect(effect.clone()), out.sender());
        let built =
            String::from_utf8(build_mime(&out, id.as_str(), 1_788_912_000).expect("builds"))
                .expect("utf-8");
        assert!(
            built.contains(&format!("Message-ID: <{effect}@example.test>")),
            "{built}"
        );
    }
}
