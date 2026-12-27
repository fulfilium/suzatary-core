//! Whether this phone gets notifications: one reading of the box's push, what the app holds and
//! whether this device signs.

use suzatary_cards::wire::cards::{Lack, Notified, PhoneApp, Push};

use crate::settings::{KeyStanding, Signing};

/// What Settings says of this phone's notifications.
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
        let phones = match push {
            Push::Sends { phones } => phones.as_slice(),
            Push::NoPlugin | Push::NoSender | Push::NoKey => &[],
        };
        // Where the box cannot send, that is what every phone hears, whatever its app said.
        let where_sent = |heard: Option<Self>| match push {
            Push::NoPlugin => Some(Self::NoPlugin),
            Push::NoSender => Some(Self::NoSender),
            Push::NoKey => Some(Self::NoKey),
            Push::Sends { .. } => heard,
        };
        match app.reading(signing.key(), phones) {
            Notified::NoApp | Notified::Unheard => None,
            Notified::Gets => where_sent(Some(Self::Gets)),
            Notified::Lacks(lack) => where_sent(match lack {
                Lack::Update => Some(Self::Update),
                Lack::Refused => Some(Self::Refused),
                Lack::Awaited => Self::unregistered(signing, Self::Awaited),
                Lack::Denied(e) => Self::unregistered(signing, Self::Denied(e)),
                Lack::Unsent(digest) => Self::unregistered(signing, Self::Register(digest)),
            }),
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
    use suzatary_cards::wire::cards::{Phone, Said};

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
        let spoke = |said| PhoneApp::Spoke {
            version: None,
            said,
        };
        let holding = |digest: &str| {
            spoke(Said::Holding {
                digest: digest.to_owned(),
            })
        };
        let denied = || {
            spoke(Said::Denied {
                e: "no answer".to_owned(),
            })
        };
        let phones = [
            PhoneApp::Outdated,
            spoke(Said::Refused),
            spoke(Said::Awaited),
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
            for app in [spoke(Said::Awaited), denied(), holding("new")] {
                assert_eq!(Notice::of(&sends, &app, &signing), said);
            }
        }
    }
}
