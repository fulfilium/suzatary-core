//! What the health register says of each mail account and device, as the reading its rows of
//! the upkeep chain are kept by (`keep`): broken once a source has stalled, past its class's
//! bound, and holding once it succeeds. A row's id names its source alone.

use std::collections::BTreeMap;

use prodrome_data::sign::PublicKey;
use suzatary_base::zone::Zone;
use suzatary_health::health::{Healths, Instant, Reading as Health, SourceKey};

use crate::secretary::conditions::{Family, Reading, Verdict};
use crate::secretary::keep::{Evidence, on_the_owners_clock};

const MAIL: &str = "mailsync";
const DEVICE: &str = "devicereport";
/// The hex digits of a source's digest in its row's id.
const DIGITS: usize = 12;

/// What a stalled source names: the account whose sync failed, or the device that holds answers.
enum Subject<'a> {
    Mail(&'a str),
    Device(&'a PublicKey),
}

impl<'a> Subject<'a> {
    fn of(source: &'a SourceKey) -> Option<Self> {
        match source {
            SourceKey::Mail(account) => Some(Self::Mail(account.as_str())),
            SourceKey::Device(key) => Some(Self::Device(key)),
            SourceKey::Plugin(_)
            | SourceKey::Link { .. }
            | SourceKey::Drive
            | SourceKey::Search => None,
        }
    }

    /// Its row's id: a prefix and a digest of its name, since a todo id is letters and digits
    /// and an address is not.
    fn todo(&self) -> String {
        use sha2::Digest as _;
        let (prefix, name) = match self {
            Self::Mail(account) => (MAIL, account.to_lowercase()),
            Self::Device(key) => (DEVICE, key.as_str().to_owned()),
        };
        let digest = hex::encode(sha2::Sha256::digest(name));
        format!("{prefix}{}", &digest[..DIGITS])
    }

    /// Its failure since `since`: the box's own text, with every name escaped as data. A mail
    /// sync's words stay out of it; a device's report words are the box's own (a build, a
    /// class, a store and the core's error), and hold nothing a person wrote.
    fn evidence(&self, zone: Zone, since: Instant, words: &str) -> Evidence {
        let since = on_the_owners_clock(zone, since);
        let (body, detail) = match self {
            Self::Mail(account) => (
                format!("Restore the mail sync of {account}"),
                format!(
                    "It has not synced since {since}; the Settings page shows what its sync \
                     says now."
                ),
            ),
            Self::Device(key) => (
                format!(
                    "Find why device {} holds answers it could not hand over",
                    &key.as_str()[..8]
                ),
                format!(
                    "Device {} has held them since {since}; it says: {words}",
                    key.as_str()
                ),
            ),
        };
        Evidence::plain(&body, &detail, None)
    }
}

/// The register as a reading at `now`. A failure younger than its class's bound is unread, and a
/// register that names no account or device says nothing.
#[must_use]
pub fn reading(healths: &Healths<SourceKey>, now: Instant, zone: Zone) -> Reading<Evidence> {
    let said: BTreeMap<String, Verdict<Evidence>> = healths
        .readings()
        .filter_map(|(source, health)| {
            let subject = Subject::of(source)?;
            let verdict = match &health {
                Health::Ok { .. } => Verdict::Holds,
                Health::Failing { words, since, .. } => match health.stalled_since(now) {
                    Some(_) => Verdict::Broken(subject.evidence(zone, *since, words)),
                    None => Verdict::Unread,
                },
            };
            Some((subject.todo(), verdict))
        })
        .collect();
    let families: &[&str] = if said.is_empty() {
        &[]
    } else {
        &[MAIL, DEVICE]
    };
    Reading {
        read: "The health register shows this source working, or no longer holds it.".to_owned(),
        cleared: families
            .iter()
            .map(|prefix| Family {
                prefix: (*prefix).to_owned(),
                digits: DIGITS,
            })
            .collect(),
        said,
    }
}
