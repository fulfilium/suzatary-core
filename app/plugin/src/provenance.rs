//! The provenance law: a message a plugin hands back may land only when its bytes are bytes the
//! host itself received in the same call.
//!
//! A call's [`Received`] holds the sha256 of each byte string the host handed the plugin: the body
//! of each IMAP literal, and each whole base64url token of each body `fetch` returned (Gmail's
//! `format=raw` answers carry the message as one such token). It lives in one call's store, so
//! it starts empty and bytes of an earlier call are never in it. A token is a maximal run of
//! `A-Z a-z 0-9 - _` and at most two `=`; a part of a token is not admitted, since it would
//! decode to part of what the server sent, such as a message attached inside another.
//!
//! Cost: at most one digest for every two bytes received, so the answer caps bound the set.

use std::collections::HashSet;
use std::fmt;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use base64::Engine as _;
use base64::engine::{DecodePaddingMode, GeneralPurpose, GeneralPurposeConfig};
use sha2::{Digest as _, Sha256};

type Digest = [u8; 32];

/// What one call received, as digests. A clone is another handle on the same set, so the session
/// that reads literals and the writer that holds them to the law see one record.
#[derive(Debug, Clone, Default)]
pub struct Received {
    digests: Arc<Mutex<HashSet<Digest>>>,
}

/// A message no answer of the call carried. The run that returned it learns nothing.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("message {at} of the answer, sha256 {digest}, is no bytes this call received")]
pub struct Forged {
    /// Its place in the plugin's answer, from 0.
    pub at: usize,
    /// The first 16 hex digits of its sha256: the message is the plugin's bytes, so it is named
    /// and never shown.
    pub digest: String,
}

/// Gmail's alphabet, with or without its padding.
const BASE64URL: GeneralPurpose = GeneralPurpose::new(
    &base64::alphabet::URL_SAFE,
    GeneralPurposeConfig::new().with_decode_padding_mode(DecodePaddingMode::Indifferent),
);

impl Received {
    fn held(&self) -> MutexGuard<'_, HashSet<Digest>> {
        self.digests.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// The body of an IMAP literal the host's client read.
    pub fn literal(&self, body: &[u8]) {
        self.held().insert(digest(body));
    }

    /// A body `fetch` returned: each of its base64url tokens that decodes.
    pub fn fetched(&self, body: &[u8]) {
        let mut held = self.held();
        for token in tokens(body) {
            if let Ok(bytes) = BASE64URL.decode(token) {
                held.insert(digest(&bytes));
            }
        }
    }

    /// What `other` received, too: a call holds one set, whatever the sessions it opened.
    pub fn extend(&self, other: &Self) {
        let theirs = other.held().clone();
        self.held().extend(theirs);
    }

    /// The law over a whole answer: every message is bytes this call received, or the first one
    /// that is not.
    pub fn admit<B: AsRef<[u8]>>(&self, messages: &[B]) -> Result<(), Forged> {
        let held = self.held();
        match messages
            .iter()
            .map(|message| digest(message.as_ref()))
            .enumerate()
            .find(|(_, digest)| !held.contains(digest))
        {
            None => Ok(()),
            Some((at, digest)) => Err(Forged {
                at,
                digest: Hex(&digest[..8]).to_string(),
            }),
        }
    }
}

fn digest(bytes: &[u8]) -> Digest {
    Sha256::digest(bytes).into()
}

/// Every maximal base64url run of `body`, each with the `=` that directly follows it, at most
/// two.
fn tokens(body: &[u8]) -> impl Iterator<Item = &[u8]> {
    let letter = |b: &u8| b.is_ascii_alphanumeric() || *b == b'-' || *b == b'_';
    let mut rest = body;
    std::iter::from_fn(move || {
        let start = rest.iter().position(letter)?;
        let run = rest[start..]
            .iter()
            .position(|b| !letter(b))
            .map_or(rest.len(), |len| start + len);
        let padding = rest[run..]
            .iter()
            .take(2)
            .take_while(|b| **b == b'=')
            .count();
        let token = &rest[start..run + padding];
        rest = &rest[run + padding..];
        Some(token)
    })
}

struct Hex<'a>(&'a [u8]);

impl fmt::Display for Hex<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.iter().try_for_each(|b| write!(f, "{b:02x}"))
    }
}

#[cfg(test)]
mod tests {
    use base64::engine::general_purpose::{URL_SAFE, URL_SAFE_NO_PAD};
    use proptest::prelude::*;

    use super::*;

    fn message(subject: &str) -> Vec<u8> {
        format!(
            "Date: Mon, 7 Sep 2026 12:00:00 +0000\r\nFrom: ada@example.test\r\n\
             To: bob@example.test\r\nSubject: {subject}\r\n\r\nhello\r\n"
        )
        .into_bytes()
    }

    /// A Gmail `format=raw` answer, as `fetch` hands back its body.
    fn gmail(raw: &str) -> Vec<u8> {
        format!(r#"{{"id":"18c0ffee","threadId":"18c0ffee","raw":"{raw}","sizeEstimate":120}}"#)
            .into_bytes()
    }

    #[test]
    fn the_law_admits_a_message_the_call_received_as_an_imap_literal() {
        let received = Received::default();
        received.literal(&message("a literal"));
        assert_eq!(received.admit(&[message("a literal")]), Ok(()));
    }

    #[test]
    fn the_law_refuses_a_message_no_answer_of_the_call_carried_and_names_its_place() {
        let received = Received::default();
        received.literal(&message("carried"));
        received.fetched(&gmail(&URL_SAFE.encode(message("fetched"))));
        let forged = received
            .admit(&[message("carried"), message("never sent")])
            .expect_err("a forged message");
        assert_eq!(forged.at, 1);
        assert_eq!(
            forged.digest,
            Hex(&digest(&message("never sent"))[..8]).to_string()
        );
    }

    /// Each call's set is its own: what an earlier call received admits nothing now.
    #[test]
    fn the_law_refuses_bytes_an_earlier_call_received() {
        let earlier = Received::default();
        earlier.literal(&message("yesterday"));
        earlier.fetched(&gmail(&URL_SAFE.encode(message("yesterday by fetch"))));
        assert_eq!(earlier.admit(&[message("yesterday")]), Ok(()));
        let now = Received::default();
        now.literal(&message("today"));
        assert_eq!(now.admit(&[message("yesterday")]).map_err(|f| f.at), Err(0));
        assert_eq!(
            now.admit(&[message("yesterday by fetch")])
                .map_err(|f| f.at),
            Err(0)
        );
    }

    /// Half a token decodes to part of what the server sent, which is no message it sent.
    #[test]
    fn the_law_refuses_part_of_a_token() {
        let whole = message("whole");
        let encoded = URL_SAFE_NO_PAD.encode([whole.as_slice(), b"tail"].concat());
        let received = Received::default();
        received.fetched(&gmail(&encoded));
        assert!(received.admit(&[whole]).is_err());
    }

    proptest! {
        /// Whatever the bytes, the padding and the JSON around them, a message whose base64url is a
        /// token of a fetched body is admitted, and the same bytes with one more byte are not.
        #[test]
        fn the_law_admits_a_message_whose_base64url_is_a_token_of_a_fetched_body(
            raw in proptest::collection::vec(any::<u8>(), 1..512),
            padded in any::<bool>(),
            before in "[ :,\\[{\"]{0,3}",
            after in "[ :,\\]}\"]{0,3}",
        ) {
            let engine = if padded { URL_SAFE } else { URL_SAFE_NO_PAD };
            let body = format!(r#"{{"id":"msg1","raw":{before}{}{after}}}"#, engine.encode(&raw));
            let received = Received::default();
            received.fetched(body.as_bytes());
            prop_assert_eq!(received.admit(&[&raw]), Ok(()));
            prop_assert!(received.admit(&[[raw.as_slice(), b"!"].concat()]).is_err());
        }
    }
}
