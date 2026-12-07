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
use suzatary_plugin::{Credential, Effects, SignIn, credential};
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

    /// The table named `plugin`, which the roster's check makes at most one account's; another
    /// account of the same bundle has a table of its own.
    #[must_use]
    pub fn of(&self, plugin: &str) -> Option<&Allowed> {
        (self.manifests.iter())
            .find(|manifest| manifest.name().as_str() == plugin)
            .map(Manifest::allowed)
    }

    #[must_use]
    pub fn manifests(&self) -> &[Manifest] {
        &self.manifests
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

    /// Asks for the device code that signs `by` in to the grant its table declares for `slot`.
    /// The sign-in keeps its refresh token under that grant's name and no other.
    ///
    /// # Errors
    /// [`OauthError::Refused`] naming a table or a slot with no grant, or a grant that is no device
    /// code, and the provider's refusal, among them [`OauthError::AdminApproval`].
    pub fn begin_sign_in(&self, by: &ByPlugin, slot: Slot) -> Result<SignIn, OauthError> {
        let grant = self
            .of(&by.plugin)
            .and_then(|table| slot_grant(table, slot))
            .ok_or_else(|| OauthError::Refused {
                code: "grant".to_owned(),
                description: format!(
                    "the plugin {} declares no {slot} grant to sign in to",
                    by.plugin,
                    slot = slot.name()
                ),
            })?;
        SignIn::begin(grant, &self.effects)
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
            Err(Refusal::NeedsAdministrator {
                code, description, ..
            }) => Ok(Silent::NeedsLogin(NeedsLogin::AdminApproval {
                email: account.to_string(),
                slot: Calendar::SLOT,
                code: code.to_string(),
                description: description.to_string(),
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
    use suzatary_google::calendar::Provider;
    use suzatary_io_access::http::{Resp, Scripted};
    use suzatary_io_access::secrets::{Resolves, SecretError};
    use suzatary_mail::mail::folders::Folders;
    use suzatary_plugin::{Keeps, Rotated, Wall};

    use super::*;

    const MICROSOFT: &str = r#"
        [[plugins]]
        name = "microsoft"
        from = "data:plugins/microsoftmail"
        component = "sha256:0000000000000000000000000000000000000000000000000000000000000000"
        schema = "sha256:1111111111111111111111111111111111111111111111111111111111111111"
        origins = ["https://graph.example.test"]

        [[plugins.grants]]
        name = "PLUGIN_MICROSOFT_CALENDAR"
        flow = { kind = "device-code", token = "https://login.example.test/token", device = "https://login.example.test/devicecode", client-id = "client-1", scope = "calendars" }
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

    fn manifests() -> Vec<Manifest> {
        #[derive(serde::Deserialize)]
        struct Instance {
            #[serde(deserialize_with = "suzatary_services::plugin::manifests")]
            plugins: Vec<Manifest>,
        }
        toml::from_str::<Instance>(MICROSOFT)
            .expect("a table")
            .plugins
    }

    fn microsoft_table() -> ByPlugin {
        ByPlugin {
            plugin: "microsoft".to_owned(),
            inbox_folders: Folders::inbox(),
            kept_folders: Vec::new(),
        }
    }

    /// A secret store that records what a sign-in keeps.
    struct Kept(std::sync::Mutex<Vec<(String, String)>>);

    impl Resolves for Kept {
        fn get(&self, _: &str, _: &str) -> Result<Option<Secret>, SecretError> {
            Ok(None)
        }
    }

    impl Keeps for Kept {
        fn keep(&self, rotated: Rotated) -> Result<(), SecretError> {
            self.0.lock().expect("the lock").push((
                rotated.name().to_string(),
                rotated.value().expose().to_owned(),
            ));
            Ok(())
        }
    }

    fn tables_over(answers: Vec<Resp>) -> (Tables, Arc<Scripted>, Arc<Kept>) {
        let http = Arc::new(Scripted::answering(answers.into_iter().map(Ok).collect()));
        let kept = Arc::new(Kept(std::sync::Mutex::new(Vec::new())));
        let effects = Effects {
            http: Arc::clone(&http) as _,
            secrets: Arc::clone(&kept) as _,
            wall: Wall::System,
        };
        (Tables::new(manifests(), effects), http, kept)
    }

    /// A security boundary: a sign-in keeps its refresh token under the grant its table declares
    /// for the slot and under no other name, and a slot with no grant asks the provider nothing.
    #[test]
    fn a_sign_in_writes_only_under_a_grant_the_table_declares() {
        let code = r#"{"device_code": "d1", "user_code": "ABCD", "verification_uri": "https://login.example.test/device", "interval": 1, "expires_in": 900}"#;
        let waiting = r#"{"error": "authorization_pending"}"#;
        let granted =
            r#"{"access_token": "EwB.minted", "refresh_token": "0.AAA-new", "expires_in": 3600}"#;
        let (tables, http, kept) = tables_over(vec![
            Resp::new(200, code),
            Resp::new(400, waiting),
            Resp::new(200, granted),
        ]);
        let by = microsoft_table();

        let signing = tables
            .begin_sign_in(&by, Slot::Calendar)
            .expect("the calendar grant signs in");
        signing
            .finish(tables.effects(), &|_| {})
            .expect("the owner signed in");
        assert_eq!(
            *kept.0.lock().expect("the lock"),
            [(
                "PLUGIN_MICROSOFT_CALENDAR".to_owned(),
                "0.AAA-new".to_owned()
            )]
        );
        let urls: Vec<String> = http.sent().iter().map(|sent| sent.url.clone()).collect();
        assert_eq!(
            urls,
            [
                "https://login.example.test/devicecode",
                "https://login.example.test/token",
                "https://login.example.test/token",
            ]
        );

        let before = http.sent().len();
        let refused = tables.begin_sign_in(&by, Slot::Imap);
        assert!(
            matches!(refused, Err(OauthError::Refused { .. })),
            "the table declares no imap grant: {refused:?}"
        );
        assert_eq!(http.sent().len(), before, "and nothing was asked");
        assert_eq!(kept.0.lock().expect("the lock").len(), 1);
    }

    /// A stored format: two tables of one bundle, each read by its own account, parse. Each
    /// table's grants are in its own namespace and its cursor is its own, both run the same
    /// bundle, and a table that names another table's grant is refused when the file is read.
    #[test]
    fn two_tables_of_one_bundle_keep_their_grants_and_cursors_apart() {
        #[derive(Debug, serde::Deserialize)]
        struct Instance {
            #[serde(deserialize_with = "suzatary_services::plugin::manifests")]
            plugins: Vec<Manifest>,
            accounts: suzatary_mail::mail::account::Roster,
        }
        let second = MICROSOFT
            .replace("name = \"microsoft\"", "name = \"microsoft2\"")
            .replace("PLUGIN_MICROSOFT_", "PLUGIN_MICROSOFT2_");
        let accounts = r#"
            [[accounts]]
            email = "ada@example.test"
            subdir = "ada-at-example-test"
            sync = "plugin"
            plugin = "microsoft"
            inbox_folders = ["INBOX"]

            [[accounts]]
            email = "grace@example.test"
            subdir = "grace-at-example-test"
            sync = "plugin"
            plugin = "microsoft2"
            inbox_folders = ["INBOX"]
        "#;
        let read = |plugins: &str| toml::from_str::<Instance>(&format!("{accounts}{plugins}"));
        let instance = read(&format!("{MICROSOFT}{second}")).expect("two tables of one bundle");
        let tables = Tables::new(
            instance.plugins,
            tables_over(Vec::new()).0.effects().clone(),
        );
        let state = std::path::Path::new("/state");
        let read_by: Vec<(String, String, String)> = (instance.accounts.accounts().iter())
            .map(|account| {
                let Sync::Plugin(by) = &account.sync else {
                    panic!("a plugin account");
                };
                let table = tables.of(&by.plugin).expect("its table");
                let grant = slot_grant(table, Slot::Calendar).expect("its calendar grant");
                assert!(
                    Provider::is_microsoft(&account.sync, tables.manifests()),
                    "{}",
                    by.plugin
                );
                let cursor = crate::plugged::cursor_file(state, account, &by.plugin);
                (
                    by.plugin.clone(),
                    grant.name().to_string(),
                    cursor.display().to_string(),
                )
            })
            .collect();
        assert_eq!(
            read_by,
            [
                (
                    "microsoft".to_owned(),
                    "PLUGIN_MICROSOFT_CALENDAR".to_owned(),
                    "/state/ada-at-example-test.microsoft.cursor".to_owned()
                ),
                (
                    "microsoft2".to_owned(),
                    "PLUGIN_MICROSOFT2_CALENDAR".to_owned(),
                    "/state/grace-at-example-test.microsoft2.cursor".to_owned()
                ),
            ]
        );
        let bundles: Vec<&str> = (tables.manifests().iter())
            .map(|table| table.pin().from.bundle().as_str())
            .collect();
        assert_eq!(bundles, ["microsoftmail", "microsoftmail"]);
        let borrowed = second.replace("PLUGIN_MICROSOFT2_CALENDAR", "PLUGIN_MICROSOFT_CALENDAR");
        let refused = read(&format!("{MICROSOFT}{borrowed}"))
            .expect_err("a grant of another table, declared with a flow");
        assert!(
            refused
                .message()
                .contains("must start with PLUGIN_MICROSOFT2_"),
            "{refused}"
        );
    }

    /// An answer that needs an administrator's approval reads as that class, for a sign-in that
    /// begins and for a refresh of the kept grant, and a later tap does not mend it.
    #[test]
    fn an_administrators_approval_is_its_own_class_for_a_plugin_account() {
        let refusal = r#"{"error": "invalid_grant", "error_codes": [65001], "error_description": "AADSTS65001: the user or administrator has not consented"}"#;
        let (tables, _, _) = tables_over(vec![Resp::new(400, refusal)]);
        let begun = tables.begin_sign_in(&microsoft_table(), Slot::Calendar);
        assert!(
            matches!(begun, Err(OauthError::AdminApproval { .. })),
            "{begun:?}"
        );

        let (tables, _, _) = tables_over(vec![Resp::new(400, refusal)]);
        let account = EmailAddress::new("ada@example.test").expect("an address");
        let held = Arc::new(Held(vec![("PLUGIN_MICROSOFT_CALENDAR", "0.AAA-refresh")]));
        let tables = Tables::new(
            manifests(),
            Effects {
                secrets: held,
                ..tables.effects().clone()
            },
        );
        let read = tables.through_grant(
            &microsoft_table(),
            Towards::Read,
            (&account, "https://graph.example.test/v1.0/me/calendars"),
        );
        assert!(
            matches!(
                read,
                Ok(Silent::NeedsLogin(NeedsLogin::AdminApproval { .. }))
            ),
            "{read:?}"
        );
    }
}
