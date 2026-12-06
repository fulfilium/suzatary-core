//! The `[[plugins]]` tables of an instance, as an account that a plugin reads asks them: the grant
//! of one of its slots, whether that grant is signed in, and the bearer for its calendar.
//!
//! A table's grant takes a slot when its name ends in the slot's word: `PLUGIN_MICROSOFT_IMAP`
//! takes `imap`, `PLUGIN_MICROSOFT_CALENDAR` takes `calendar`.

use std::time::Duration;

use suzatary_base::capability::CalendarToken;
use suzatary_health::health::plugin::{PluginUrl, Refusal};
use suzatary_io_access::secrets::state;
use suzatary_mail::mail::account::{ByPlugin, MailAccount, Sync};
use suzatary_mail::mail::address::EmailAddress;
use suzatary_mail::mail::oauth::{Calendar, NeedsLogin, OauthError, Protocol as _, Silent};
use suzatary_mail::mail::slot::Slot;
use suzatary_plugin::{Credential, Effects, credential};
use suzatary_services::plugin::{Allowed, Grant, Manifest, Place, Reads, Sends};

use crate::oauth::TokenStore;

/// How long one sign-in of a grant may take.
pub(crate) const SIGN_IN_WITHIN: Duration = Duration::from_secs(30);

/// The reason the secret store's audit records when a table's grant is looked up.
const ASKING: &str = "the sign-in state of a plugin account's grant";

/// The tables an instance declares, and what a run of one reaches.
#[derive(Clone)]
pub struct Tables {
    manifests: Vec<Manifest>,
    effects: Effects,
}

impl Tables {
    #[must_use]
    pub fn new(manifests: Vec<Manifest>, effects: Effects) -> Self {
        Self { manifests, effects }
    }

    /// The table named `plugin`, which the roster's check makes at most one account's.
    #[must_use]
    pub fn of(&self, plugin: &str) -> Option<&Allowed> {
        (self.manifests.iter())
            .find(|manifest| manifest.name().as_str() == plugin)
            .map(Manifest::allowed)
    }

    /// What a run of a table reaches and signs in with.
    #[must_use]
    pub fn effects(&self) -> &Effects {
        &self.effects
    }

    /// Whether `by`'s grant for `slot` is declared and holds a value.
    #[must_use]
    pub fn holds(&self, by: &ByPlugin, slot: Slot) -> bool {
        self.of(&by.plugin)
            .and_then(|table| slot_grant(table, slot))
            .is_some_and(|grant| {
                state(&self.effects.secrets.get(grant.name().as_str(), ASKING)).is_set()
            })
    }

    /// A token for the calendar of `account` toward `towards`: the token store's for an account
    /// that signs in to Microsoft over IMAP, and a plugin account's table's grant for the
    /// calendar slot, sent only to a url that grant reaches. A read asks the grant for a read, and a
    /// write asks it for a send, so a grant declared for reading alone never writes an event.
    ///
    /// # Errors
    /// The token store's, or [`OauthError::Refused`] naming why a table's grant gave none: no such
    /// grant, a url it does not reach, or a sign-in the provider or the store refused.
    pub fn calendar_access(
        &self,
        tokens: &TokenStore,
        account: &MailAccount,
        towards: Towards,
    ) -> Result<Silent<CalendarToken>, OauthError> {
        match &account.sync {
            Sync::Plugin(by) => {
                let url = towards.url(&tokens.graph());
                self.through_grant(by, towards, (account.email.address(), &url))
            }
            Sync::MsImap(_) | Sync::Google | Sync::Gmail | Sync::Proton(_) => {
                tokens.access::<Calendar>(account)
            }
        }
    }

    fn through_grant(
        &self,
        by: &ByPlugin,
        towards: Towards,
        (account, url): (&EmailAddress, &str),
    ) -> Result<Silent<CalendarToken>, OauthError> {
        let refused = |why: String| OauthError::Refused {
            code: "calendar grant".to_owned(),
            description: why,
        };
        let grant = self
            .of(&by.plugin)
            .and_then(|table| slot_grant(table, Slot::Calendar))
            .ok_or_else(|| {
                refused(format!(
                    "the plugin {} declares no calendar grant",
                    by.plugin
                ))
            })?;
        let place = PluginUrl::parse(url).ok_or_else(|| refused(format!("{url} is not a url")))?;
        let at = Place::Url(&place);
        let signed = match towards {
            Towards::Read => grant
                .admit::<Reads>(at)
                .map(|admitted| credential(&admitted, &self.effects, SIGN_IN_WITHIN)),
            Towards::Write => grant
                .admit::<Sends>(at)
                .map(|admitted| credential(&admitted, &self.effects, SIGN_IN_WITHIN)),
        }
        .map_err(|unadmitted| refused(unadmitted.to_string()))?;
        match signed {
            Ok(Credential::Bearer(token)) => Ok(Silent::Token(CalendarToken::from_refresh(token))),
            Ok(Credential::Password(_)) => Err(refused(format!(
                "{} signs in with a password",
                grant.name()
            ))),
            Err(Refusal::CredentialUnset(_)) => Ok(Silent::NeedsLogin(NeedsLogin::NeverGranted {
                email: account.to_string(),
                slot: Calendar::SLOT,
            })),
            Err(other) => Err(refused(other.to_string())),
        }
    }
}

/// The grant of `table` that takes `slot`.
#[must_use]
pub fn slot_grant(table: &Allowed, slot: Slot) -> Option<&Grant> {
    table
        .grants()
        .find(|grant| grant.name().label().eq_ignore_ascii_case(slot.name()))
}

/// Which end of Graph a calendar token is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Towards {
    /// The read of the calendars.
    Read,
    /// The write of one event.
    Write,
}

impl Towards {
    fn url(self, graph: &crate::graph::Graph) -> String {
        match self {
            Towards::Read => graph.read_url(),
            Towards::Write => graph.write_url(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use suzatary_base::capability::Secret;
    use suzatary_io_access::http::{Resp, Scripted};
    use suzatary_io_access::secrets::{Resolves, SecretError};
    use suzatary_mail::mail::folders::Folders;
    use suzatary_plugin::{Keeps, Rotated, Wall};

    use super::*;

    const MICROSOFT: &str = r#"
        [[plugins]]
        name = "microsoft"
        from = "data:plugins/microsoft"
        component = "sha256:0000000000000000000000000000000000000000000000000000000000000000"
        schema = "sha256:1111111111111111111111111111111111111111111111111111111111111111"
        origins = ["https://graph.example.test"]

        [[plugins.grants]]
        name = "PLUGIN_MICROSOFT_CALENDAR"
        flow = { kind = "device-code", token = "https://login.example.test/token", client-id = "client-1", scope = "calendars" }
        purpose = ["read"]
        origin = "https://graph.example.test"
        paths = ["/v1.0/me/"]
    "#;

    struct Held(Vec<(&'static str, &'static str)>);

    impl Resolves for Held {
        fn get(&self, name: &str, _: &str) -> Result<Option<Secret>, SecretError> {
            Ok((self.0.iter())
                .find(|(held, _)| *held == name)
                .map(|(_, value)| Secret::new(*value)))
        }
    }

    impl Keeps for Held {
        fn keep(&self, _: Rotated) -> Result<(), SecretError> {
            Ok(())
        }
    }

    /// A security boundary: a calendar's bearer is signed in only for a url its grant reaches, and
    /// an account that never signed in is told so, with nothing sent to the token endpoint.
    #[test]
    fn a_calendar_bearer_goes_only_where_its_grant_reaches() {
        #[derive(serde::Deserialize)]
        struct Instance {
            #[serde(deserialize_with = "suzatary_services::plugin::manifests")]
            plugins: Vec<Manifest>,
        }
        let manifests = toml::from_str::<Instance>(MICROSOFT)
            .expect("a table")
            .plugins;
        let by = ByPlugin {
            plugin: "microsoft".to_owned(),
            inbox_folders: Folders::inbox(),
            kept_folders: Vec::new(),
        };
        let account = EmailAddress::new("ada@example.test").expect("an address");
        let tables = |held: Vec<(&'static str, &'static str)>| {
            let token = Resp::new(200, r#"{"access_token": "EwB.minted", "expires_in": 3600}"#);
            let http = Arc::new(Scripted::always(Ok(token)));
            let effects = Effects {
                http: Arc::clone(&http) as _,
                secrets: Arc::new(Held(held)),
                wall: Wall::System,
            };
            (Tables::new(manifests.clone(), effects), http)
        };
        let calendars = "https://graph.example.test/v1.0/me/calendars";

        let (signed_in, http) = tables(vec![("PLUGIN_MICROSOFT_CALENDAR", "0.AAA-refresh")]);
        let token = signed_in.through_grant(&by, Towards::Read, (&account, calendars));
        assert!(matches!(token, Ok(Silent::Token(_))), "{token:?}");
        assert_eq!(http.sent().len(), 1);
        for elsewhere in [
            "https://elsewhere.example.test/v1.0/me/calendars",
            "https://graph.example.test/v1.0/other",
        ] {
            let refused = signed_in.through_grant(&by, Towards::Read, (&account, elsewhere));
            assert!(
                matches!(refused, Err(OauthError::Refused { .. })),
                "{elsewhere}: {refused:?}"
            );
        }
        assert_eq!(
            http.sent().len(),
            1,
            "no sign-in was asked for a url the grant does not reach"
        );
        let written = signed_in.through_grant(&by, Towards::Write, (&account, calendars));
        assert!(
            matches!(written, Err(OauthError::Refused { .. })),
            "a grant declared for reading alone writes no event: {written:?}"
        );
        assert_eq!(
            http.sent().len(),
            1,
            "and nothing was sent to the token endpoint"
        );

        let (never, http) = tables(Vec::new());
        assert!(matches!(
            never.through_grant(&by, Towards::Read, (&account, calendars)),
            Ok(Silent::NeedsLogin(NeedsLogin::NeverGranted { .. }))
        ));
        assert!(http.sent().is_empty());
        assert!(!never.holds(&by, Slot::Calendar));
        assert!(signed_in.holds(&by, Slot::Calendar));
        assert!(!signed_in.holds(&by, Slot::Imap));
    }
}
