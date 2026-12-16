//! The phones that asked to be woken: a push token is a fact about a phone, not a chain act.

use std::collections::BTreeMap;

use suzatary_base::capability::Datetime;
use suzatary_base::refusal::Refusal;
use suzatary_store::store::{Edit, Log, StoreError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    /// `android` or `ios`.
    pub platform: String,
    /// The push service's name for this app on this phone: not a secret.
    pub token: String,
    pub registered: Datetime,
    /// The device key whose signed request registered it, so revoking the key drops it.
    pub key: prodrome_data::sign::PublicKey,
}

/// An actor's phones: each token once, where it was first registered, as its latest line says.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Phones(pub Vec<Device>);

impl Phones {
    #[must_use]
    pub fn of(lines: &[Device]) -> Self {
        let mut phones: Vec<Device> = Vec::new();
        for line in lines {
            match phones.iter_mut().find(|phone| phone.token == line.token) {
                Some(phone) => phone.clone_from(line),
                None => phones.push(line.clone()),
            }
        }
        Self(phones)
    }
}

const MAX_TOKEN: usize = 4096;

#[derive(
    Debug,
    Clone,
    Copy,
    PartialEq,
    Eq,
    serde::Serialize,
    serde::Deserialize,
    ts_rs::TS,
    prodrome_data::literal::codec::Literal,
)]
#[literal(crate = prodrome_data)]
#[serde(rename_all = "lowercase")]
pub enum Platform {
    /// Firebase.
    Android,
    Ios,
}

impl Platform {
    /// As a [`Device`] stores it.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Platform::Android => "android",
            Platform::Ios => "ios",
        }
    }
}

/// The push service's name for this app on one phone: one non-empty line of at most 4096 bytes.
#[derive(Debug, Clone, PartialEq, Eq, prodrome_data::literal::codec::Literal)]
#[literal(crate = prodrome_data, new = PushToken::stored)]
pub struct PushToken(String);

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("a push token is one non-empty line of at most {MAX_TOKEN} bytes")]
pub struct NotAPushToken;

impl PushToken {
    pub fn new(text: &str) -> Result<Self, NotAPushToken> {
        Self::shaped(text.trim().to_owned())
    }

    fn stored(text: String) -> Result<Self, prodrome_data::literal::ProdromeError> {
        Self::shaped(text)
            .map_err(|failed| prodrome_data::literal::ProdromeError::invalid(failed.to_string()))
    }

    fn shaped(text: String) -> Result<Self, NotAPushToken> {
        (!text.is_empty() && text.len() <= MAX_TOKEN && !text.chars().any(char::is_whitespace))
            .then_some(Self(text))
            .ok_or(NotAPushToken)
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Records that `key` registered `token` for `actor`, at `at`. A token held already is replaced
/// by this line, so its key and day are the latest asker's.
pub fn register(
    devices: &dyn Log<String, Device>,
    actor: &prodrome_data::event::Actor,
    platform: Platform,
    token: &PushToken,
    at: Datetime,
    key: &prodrome_data::sign::PublicKey,
) -> Result<(), Refusal> {
    let line = Device {
        platform: platform.as_str().to_owned(),
        token: token.as_str().to_owned(),
        registered: at,
        key: key.clone(),
    };
    devices.edit(&actor.as_str().to_owned(), &mut |_| {
        Ok(Edit::Push(line.clone()))
    })?;
    Ok(())
}

/// Whether `actor` holds `token` for `platform` as `key` registered it, which is the state a
/// registration leaves.
pub fn holds(
    devices: &dyn Log<String, Device>,
    actor: &prodrome_data::event::Actor,
    platform: Platform,
    token: &PushToken,
    key: &prodrome_data::sign::PublicKey,
) -> Result<bool, StoreError> {
    let lines = devices.lines_if_any(&actor.as_str().to_owned())?;
    Ok(Phones::of(&lines).0.iter().any(|phone| {
        phone.token == token.as_str() && phone.platform == platform.as_str() && phone.key == *key
    }))
}

pub fn everyone(devices: &dyn Log<String, Device>) -> Result<BTreeMap<String, Phones>, StoreError> {
    devices
        .keys()?
        .into_iter()
        .map(|actor| {
            let phones = Phones::of(&devices.lines_if_any(&actor)?);
            Ok((actor, phones))
        })
        .collect()
}

/// Drop every token device `key` registered, for every actor, and say how many.
pub fn forget_device(
    devices: &dyn Log<String, Device>,
    key: &prodrome_data::sign::PublicKey,
) -> Result<usize, Refusal> {
    let mut dropped = 0;
    for actor in devices.keys()? {
        devices.edit(&actor, &mut |lines| {
            let Phones(mut phones) = Phones::of(lines);
            let before = phones.len();
            phones.retain(|phone| phone.key != *key);
            dropped += before - phones.len();
            Ok(Edit::Replace(phones))
        })?;
    }
    Ok(dropped)
}

/// Drop a token the push service called dead, leaving the actor's other phones as they fold.
pub fn forget(devices: &dyn Log<String, Device>, actor: &str, token: &str) -> Result<(), Refusal> {
    devices.edit(&actor.to_owned(), &mut |lines| {
        let Phones(mut phones) = Phones::of(lines);
        phones.retain(|phone| phone.token != token);
        Ok(Edit::Replace(phones))
    })?;
    Ok(())
}
