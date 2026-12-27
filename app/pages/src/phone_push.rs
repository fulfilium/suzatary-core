//! Whether this phone gets notifications: one reading of the box's push, what the app holds and
//! whether this device signs.

use prodrome_json::FromJson;
use suzatary_cards::wire::cards::Push;
use ts_rs::TS;

use crate::settings::{KeyStanding, Signing};

/// What the app on this device told the page.
#[derive(Debug, Clone, PartialEq, Eq, FromJson, TS)]
#[serde(tag = "type")]
pub(crate) enum PhoneApp {
    Browser,
    /// The app has told nothing yet.
    Unheard,
    /// An app of another version than this page's.
    Outdated,
    Refused,
    /// Allowed, and Google has not answered with a token yet.
    Awaited,
    /// Google gave no token, with why in its own word.
    Denied {
        e: String,
    },
    /// `digest` is the token's SHA-256 in hex.
    Holding {
        digest: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Notice<'a> {
    Gets,
    NoPlugin,
    NoSender,
    NoKey,
    Update,
    Refused,
    Untrusted,
    Reads,
    CannotSign,
    Awaited,
    Denied(&'a str),
    /// The box holds no token of this phone, and this device can hand it the one of this digest.
    Register(&'a str),
}

impl<'a> Notice<'a> {
    /// Nothing where there is no phone to speak of, or not enough is known yet.
    pub(crate) fn of(push: &Push, app: &'a PhoneApp, signing: &Signing) -> Option<Self> {
        match (app, push) {
            (PhoneApp::Browser | PhoneApp::Unheard, _) => None,
            (
                PhoneApp::Outdated
                | PhoneApp::Refused
                | PhoneApp::Awaited
                | PhoneApp::Denied { .. }
                | PhoneApp::Holding { .. },
                Push::NoPlugin,
            ) => Some(Self::NoPlugin),
            (
                PhoneApp::Outdated
                | PhoneApp::Refused
                | PhoneApp::Awaited
                | PhoneApp::Denied { .. }
                | PhoneApp::Holding { .. },
                Push::NoSender,
            ) => Some(Self::NoSender),
            (
                PhoneApp::Outdated
                | PhoneApp::Refused
                | PhoneApp::Awaited
                | PhoneApp::Denied { .. }
                | PhoneApp::Holding { .. },
                Push::NoKey,
            ) => Some(Self::NoKey),
            (PhoneApp::Outdated, Push::Sends { .. }) => Some(Self::Update),
            (PhoneApp::Refused, Push::Sends { .. }) => Some(Self::Refused),
            (PhoneApp::Awaited, Push::Sends { .. }) => Self::unregistered(signing, Self::Awaited),
            (PhoneApp::Denied { e }, Push::Sends { .. }) => {
                Self::unregistered(signing, Self::Denied(e))
            }
            (PhoneApp::Holding { digest }, Push::Sends { phones }) => match signing {
                Signing::Keyed { key, .. }
                    if phones.iter().any(|p| p.key == *key && p.token == *digest) =>
                {
                    Some(Self::Gets)
                }
                Signing::Unheard
                | Signing::Reads
                | Signing::Unsupported { .. }
                | Signing::Unreadable { .. }
                | Signing::Keyed { .. } => Self::unregistered(signing, Self::Register(digest)),
            },
        }
    }

    /// Why the box holds no token of this phone; `mend` where the device could give it one.
    fn unregistered(signing: &Signing, mend: Self) -> Option<Self> {
        match signing {
            Signing::Unheard => None,
            Signing::Reads => Some(Self::Reads),
            Signing::Unsupported { .. } | Signing::Unreadable { .. } => Some(Self::CannotSign),
            Signing::Keyed { standing, .. } => Some(match standing {
                KeyStanding::Trusted => mend,
                KeyStanding::Untrusted | KeyStanding::Revoked => Self::Untrusted,
            }),
        }
    }

    pub(crate) fn sentence(self) -> String {
        let said = match self {
            Self::Gets => "This phone gets notifications.",
            Self::NoPlugin => {
                "This phone gets no notifications: declare the fcm plugin on the box."
            }
            Self::NoSender => "This phone gets no notifications: the box has no Firebase sender.",
            Self::NoKey => {
                "This phone gets no notifications: the box cannot read the Firebase key, see Other \
                 connections."
            }
            Self::Update => "Update the app to see whether this phone gets notifications.",
            Self::Refused => {
                "This phone gets no notifications: allow them in the phone's settings."
            }
            Self::Untrusted => "This phone gets no notifications until the box trusts this device.",
            Self::Reads => "This phone gets no notifications: this login only reads.",
            Self::CannotSign => "This phone gets no notifications: this device cannot sign.",
            Self::Awaited => {
                "This phone gets no notifications yet: Google has not given it an address."
            }
            Self::Denied(e) => {
                return format!(
                    "This phone gets no notifications: Google gave it no address ({e}). Close the \
                     app and open it again to ask again."
                );
            }
            Self::Register(_) => "This phone gets no notifications yet: register it.",
        };
        said.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use suzatary_cards::wire::cards::Phone;

    #[test]
    fn the_table() {
        use Notice::*;
        let keyed = |standing| Signing::Keyed {
            key: "k".to_owned(),
            standing,
        };
        let sends = Push::Sends {
            phones: vec![Phone {
                key: "k".to_owned(),
                token: "held".to_owned(),
            }],
        };
        let holding = |digest: &str| PhoneApp::Holding {
            digest: digest.to_owned(),
        };
        let denied = || PhoneApp::Denied {
            e: "no answer".to_owned(),
        };
        let phones = [
            PhoneApp::Outdated,
            PhoneApp::Refused,
            PhoneApp::Awaited,
            denied(),
            holding("held"),
            holding("new"),
        ];
        let trusted = keyed(KeyStanding::Trusted);
        let row = |push: &Push| phones.each_ref().map(|app| Notice::of(push, app, &trusted));
        assert_eq!(row(&Push::NoPlugin), [Some(NoPlugin); 6]);
        assert_eq!(row(&Push::NoSender), [Some(NoSender); 6]);
        assert_eq!(row(&Push::NoKey), [Some(NoKey); 6]);
        assert_eq!(
            row(&sends),
            [
                Some(Update),
                Some(Refused),
                Some(Awaited),
                Some(Denied("no answer")),
                Some(Gets),
                Some(Register("new"))
            ]
        );
        for app in [PhoneApp::Browser, PhoneApp::Unheard] {
            for push in [&Push::NoPlugin, &Push::NoSender, &Push::NoKey, &sends] {
                assert_eq!(Notice::of(push, &app, &trusted), None);
            }
        }
        let signings = [
            (Signing::Unheard, None),
            (Signing::Reads, Some(Reads)),
            (Signing::Unsupported { e: String::new() }, Some(CannotSign)),
            (Signing::Unreadable { e: String::new() }, Some(CannotSign)),
            (keyed(KeyStanding::Untrusted), Some(Untrusted)),
            (keyed(KeyStanding::Revoked), Some(Untrusted)),
        ];
        for (signing, said) in signings {
            for app in [PhoneApp::Awaited, denied(), holding("new")] {
                assert_eq!(Notice::of(&sends, &app, &signing), said);
            }
        }
    }
}
