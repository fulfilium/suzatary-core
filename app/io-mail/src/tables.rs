//! The `[[plugins]]` tables of an instance, as an account that a plugin reads asks them: the grant
//! of one of its slots, whether that grant is signed in, and the bearer for its calendar write.
//!
//! A table's grant takes a slot when its name ends in the slot's word: `PLUGIN_MICROSOFT_IMAP`
//! takes `imap`, `PLUGIN_MICROSOFT_CALENDAR` takes `calendar`.

use std::collections::BTreeSet;
use std::time::Duration;

use suzatary_grant::{KeptGrant, Redirect, State, Verifier};
use suzatary_health::health::plugin::CredentialName;
use suzatary_io_access::secrets::state;
use suzatary_mail::mail::account::{AccountName, ByPlugin, MailAccount, Roster};
use suzatary_mail::mail::address::EmailAddress;
use suzatary_mail::mail::oauth::OauthError;
use suzatary_mail::mail::slot::Slot;
use suzatary_plugin::{CodeSignIn, Effects, SignIn};
use suzatary_services::plugin::{Allowed, Consent, Grant, Manifest};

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

    /// The grant `by`'s table declares for `slot`.
    #[must_use]
    pub fn grant(&self, by: &ByPlugin, slot: Slot) -> Option<&Grant> {
        self.of(&by.plugin)?
            .grants()
            .find(|grant| grant.name().label().eq_ignore_ascii_case(slot.name()))
    }

    /// The accounts of `roster` that [`watch`](crate::plugged::watch) can open: those whose
    /// table declares an `imap` grant.
    pub fn watched<'a>(
        &'a self,
        roster: &'a Roster,
    ) -> impl Iterator<Item = (AccountName, &'a MailAccount, &'a ByPlugin)> {
        roster.names().filter_map(|(name, account)| {
            let by = account.plugin()?;
            self.grant(by, Slot::Imap)?;
            Some((name, account, by))
        })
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
        self.grant(by, slot).is_some_and(|grant| self.is_set(grant))
    }

    /// Whether `by`'s table declares an authorization-code grant, and it holds a value.
    #[must_use]
    pub fn holds_account(&self, by: &ByPlugin) -> bool {
        self.of(&by.plugin)
            .and_then(Allowed::auth_code_grant)
            .is_some_and(|(grant, _)| self.is_set(grant))
    }

    fn is_set(&self, grant: &Grant) -> bool {
        state(&self.effects.secrets.get(grant.name().as_str(), ASKING)).is_set()
    }

    /// The names of the two secrets that make the client of `by`'s authorization-code grant, its
    /// id and its secret; none when the table declares no such grant.
    #[must_use]
    pub fn client_of(&self, by: &ByPlugin) -> Option<[&CredentialName; 2]> {
        let (_, flow) = self.of(&by.plugin).and_then(Allowed::auth_code_grant)?;
        let (id, secret) = flow.client();
        Some([id, secret])
    }

    /// Asks for the device code that signs `by` in to the grant its table declares for `slot`.
    /// The sign-in keeps its refresh token under that grant's name and no other.
    ///
    /// # Errors
    /// [`OauthError::Unmet`] naming a table or a slot with no grant, or a grant that is no device
    /// code, and the provider's refusal, among them [`OauthError::AdminApproval`].
    pub(crate) fn begin_sign_in(&self, by: &ByPlugin, slot: Slot) -> Result<SignIn, OauthError> {
        let grant = self.grant(by, slot).ok_or_else(|| OauthError::Unmet {
            code: "grant",
            description: format!(
                "the plugin {} declares no {slot} grant to sign in to",
                by.plugin,
                slot = slot.name()
            ),
        })?;
        SignIn::begin(grant, &self.effects)
    }

    /// Begins the consent of the authorization-code grant named `grant`, found in whichever table
    /// declares it, for `account`: the parts it asks are those every use of the grant needs, and a
    /// grant that already holds them all asks nothing.
    ///
    /// # Errors
    /// [`OauthError::Unmet`] naming a grant no table declares as an authorization code, or a
    /// client the store does not hold.
    pub fn begin_code_sign_in(
        &self,
        grant: &str,
        account: &EmailAddress,
        redirect: &Redirect,
        (state, verifier): (&State, Verifier),
    ) -> Result<CodeBegun, OauthError> {
        let refused = |wanted: &str| OauthError::Unmet {
            code: "grant",
            description: format!("no table declares {wanted} as an authorization code"),
        };
        let wanted = grant;
        let (grant, flow) = (self.manifests.iter())
            .filter_map(|manifest| manifest.allowed().auth_code_grant())
            .find(|(found, _)| found.name().as_str() == wanted)
            .ok_or_else(|| refused(wanted))?;
        let held: BTreeSet<String> = (self.effects.secrets.get(grant.name().as_str(), ASKING))
            .ok()
            .flatten()
            .and_then(|stored| KeptGrant::parse(stored.expose(), flow.parts()))
            .map(|kept| kept.parts.into_iter().collect())
            .unwrap_or_default();
        match Consent::of(&self.manifests, grant.name(), &held).ok_or_else(|| refused(wanted))? {
            Consent::Ask { asked, .. } => {
                let asked = asked.into_iter().map(str::to_owned).collect();
                let (sign_in, link) = CodeSignIn::begin(
                    (grant.name(), flow),
                    asked,
                    (account, redirect),
                    (state, verifier),
                    &self.effects,
                )?;
                Ok(CodeBegun::Ask {
                    sign_in: Box::new(sign_in),
                    link,
                })
            }
            Consent::Held => Ok(CodeBegun::Held),
        }
    }
}

/// What beginning the consent of an authorization-code grant came to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CodeBegun {
    /// The grant holds every part a use of it needs.
    Held,
    /// The owner is sent to `link`, and the callback finishes `sign_in`.
    Ask {
        sign_in: Box<CodeSignIn>,
        link: String,
    },
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use suzatary_base::capability::Secret;
    use suzatary_google::calendar::Provider;
    use suzatary_grant::Code;
    use suzatary_io_access::http::{HttpError, Resp, Scripted};
    use suzatary_io_access::secrets::{Resolves, SecretError};
    use suzatary_mail::mail::account::Sync;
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
        purpose = ["send"]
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

    /// A table holds a slot's grant only when it declares one.
    #[test]
    fn a_table_holds_the_slots_it_declares_a_grant_for() {
        let by = microsoft_table();
        let effects = |held: Vec<(&'static str, &'static str)>| Effects {
            http: Arc::new(Scripted::always(Err(HttpError::NotSent(
                "offline".to_owned(),
            )))),
            secrets: Arc::new(Held(held)),
            wall: Wall::System,
        };
        let signed_in = Tables::new(
            manifests_of(MICROSOFT),
            effects(vec![("PLUGIN_MICROSOFT_CALENDAR", "0.AAA-refresh")]),
        );
        let never = Tables::new(manifests_of(MICROSOFT), effects(Vec::new()));
        assert!(!never.holds(&by, Slot::Calendar));
        assert!(signed_in.holds(&by, Slot::Calendar));
        assert!(!signed_in.holds(&by, Slot::Imap));
    }

    fn manifests_of(text: &str) -> Vec<Manifest> {
        #[derive(serde::Deserialize)]
        struct Instance {
            #[serde(deserialize_with = "suzatary_services::plugin::manifests")]
            plugins: Vec<Manifest>,
        }
        toml::from_str::<Instance>(text).expect("a table").plugins
    }

    fn manifests() -> Vec<Manifest> {
        manifests_of(MICROSOFT)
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
            matches!(refused, Err(OauthError::Unmet { .. })),
            "the table declares no imap grant: {refused:?}"
        );
        assert_eq!(http.sent().len(), before, "and nothing was asked");
        assert_eq!(kept.0.lock().expect("the lock").len(), 1);
    }

    /// An account whose table declares no `imap` grant has no server that a session could wait on.
    #[test]
    fn only_an_account_with_an_imap_grant_is_watched() {
        let imap = MICROSOFT
            .replace("name = \"microsoft\"", "name = \"work\"")
            .replace("PLUGIN_MICROSOFT_CALENDAR", "PLUGIN_WORK_IMAP");
        let (gmail, ..) = gmail_tables(Vec::new(), Vec::new());
        let tables = Tables::new(
            manifests_of(&format!("{GMAIL}{MICROSOFT}{imap}")),
            gmail.effects().clone(),
        );
        let by_plugin = |plugin: &str| MailAccount {
            email: suzatary_testkit::world::mail::account_email(plugin),
            subdir: plugin.to_owned(),
            sync: Sync::Plugin(ByPlugin {
                plugin: plugin.to_owned(),
                inbox_folders: Folders::inbox(),
                kept_folders: Vec::new(),
            }),
        };
        let roster =
            Roster::new(["gmail", "microsoft", "work"].map(by_plugin).to_vec()).expect("a roster");
        let watched: Vec<&str> = tables
            .watched(&roster)
            .map(|(_, account, _)| account.email.as_str())
            .collect();
        assert_eq!(watched, ["work@example.test"]);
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
                let Some(by) = account.plugin() else {
                    panic!("a plugin account");
                };
                let grant = (tables.grant(by, Slot::Calendar)).expect("its calendar grant");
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

    const GMAIL: &str = r#"
        [[plugins]]
        name = "gmail"
        from = "data:plugins/gmail"
        component = "sha256:0000000000000000000000000000000000000000000000000000000000000000"
        schema = "sha256:1111111111111111111111111111111111111111111111111111111111111111"
        origins = ["https://api.example.test"]

        [[plugins.grants]]
        name = "PLUGIN_GMAIL_ACCOUNT"
        purpose = ["read", "send"]
        parts = ["mail", "calendar"]
        origin = "https://api.example.test"
        paths = ["/mail/v1/"]
        [plugins.grants.flow]
        kind = "auth-code"
        authorize = "https://auth.example.test/authorize"
        token = "https://auth.example.test/token"
        client-id = "PLUGIN_GMAIL_CLIENT_ID"
        client-secret = "PLUGIN_GMAIL_CLIENT_SECRET"
        [[plugins.grants.flow.parts]]
        name = "mail"
        sentence = "its mail"
        scopes = ["https://api.example.test/mail"]
        [[plugins.grants.flow.parts]]
        name = "calendar"
        sentence = "its calendars"
        scopes = ["https://api.example.test/calendar"]
    "#;

    /// The store of an account with a client: it answers the client's two names and what it holds
    /// under the grant, and records what a sign-in keeps.
    struct Signed {
        held: Vec<(&'static str, &'static str)>,
        kept: std::sync::Mutex<Vec<(String, String)>>,
    }

    impl Resolves for Signed {
        fn get(&self, name: &str, _: &str) -> Result<Option<Secret>, SecretError> {
            let client = [
                ("PLUGIN_GMAIL_CLIENT_ID", "client-1"),
                ("PLUGIN_GMAIL_CLIENT_SECRET", "client-secret-1"),
            ];
            Ok(client
                .iter()
                .chain(self.held.iter())
                .find(|(held, _)| *held == name)
                .map(|(_, value)| Secret::new(*value)))
        }
    }

    impl Keeps for Signed {
        fn keep(&self, rotated: Rotated) -> Result<(), SecretError> {
            self.kept.lock().expect("the lock").push((
                rotated.name().to_string(),
                rotated.value().expose().to_owned(),
            ));
            Ok(())
        }
    }

    fn id_token(email: &str) -> String {
        use base64::Engine as _;
        let part = |value: serde_json::Value| {
            base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(value.to_string())
        };
        format!(
            "{}.{}.signature",
            part(serde_json::json!({"alg": "RS256"})),
            part(serde_json::json!({"email": email, "email_verified": true}))
        )
    }

    fn granted_to(email: &str, scope: &str) -> Resp {
        let body = serde_json::json!({
            "access_token": "ya29.access",
            "refresh_token": "1//refresh",
            "expires_in": 3599,
            "scope": scope,
            "id_token": id_token(email),
        });
        Resp::new(200, body.to_string())
    }

    fn gmail_tables(
        held: Vec<(&'static str, &'static str)>,
        answers: Vec<Resp>,
    ) -> (Tables, Arc<Scripted>, Arc<Signed>) {
        let http = Arc::new(Scripted::answering(answers.into_iter().map(Ok).collect()));
        let store = Arc::new(Signed {
            held,
            kept: std::sync::Mutex::new(Vec::new()),
        });
        let effects = Effects {
            http: Arc::clone(&http) as _,
            secrets: Arc::clone(&store) as _,
            wall: Wall::System,
        };
        (Tables::new(manifests_of(GMAIL), effects), http, store)
    }

    fn callback_code(text: &str) -> Code {
        let state = State::draw(&suzatary_testkit::world::Fixed(1)).expect("a state");
        match suzatary_grant::Callback::of_query(Some(state.as_str()), Some(text), None) {
            Ok(suzatary_grant::Callback::Code { code, .. }) => code,
            other => panic!("a callback with a code: {other:?}"),
        }
    }

    fn redirect() -> suzatary_grant::Redirect {
        suzatary_grant::Redirect::of_app("https://box.example.test", suzatary_grant::CALLBACK)
            .expect("a callback")
    }

    const MAIL: &str = "https://api.example.test/mail";
    const CALENDAR: &str = "https://api.example.test/calendar";

    /// A security boundary: a consent carries the state and the verifier's challenge and never the
    /// verifier; its code is traded with that verifier alone; and the refresh token is kept under
    /// the grant's name and no other, only for the account the consent was asked for.
    #[test]
    fn a_code_sign_in_keeps_its_grant_under_its_own_name_for_the_account_asked() {
        let ada = EmailAddress::new("ada@example.test").expect("an address");
        let state = State::draw(&suzatary_testkit::world::Fixed(8)).expect("a state");
        let verifier = Verifier::draw(&suzatary_testkit::world::Fixed(7)).expect("a verifier");
        let both = format!("openid email {MAIL} {CALENDAR}");
        let (tables, http, store) =
            gmail_tables(Vec::new(), vec![granted_to("ada@example.test", &both)]);

        let begun = tables
            .begin_code_sign_in(
                "PLUGIN_GMAIL_ACCOUNT",
                &ada,
                &redirect(),
                (&state, verifier.clone()),
            )
            .expect("the grant is declared");
        let CodeBegun::Ask { sign_in, link } = begun else {
            panic!("a grant that holds nothing asks for every part");
        };
        assert!(
            link.contains(&format!("state={}", state.as_str())),
            "{link}"
        );
        assert!(
            link.contains(&format!("code_challenge={}", verifier.challenge().as_str())),
            "{link}"
        );
        assert!(!link.contains(verifier.expose()), "{link}");
        assert!(
            http.sent().is_empty(),
            "the consent asks the provider nothing"
        );

        let kept = sign_in
            .finish(&callback_code("4/code"), tables.effects())
            .expect("the provider granted it");
        assert_eq!(
            (kept.parts, kept.left_out),
            (
                BTreeSet::from(["calendar".to_owned(), "mail".to_owned()]),
                BTreeSet::new()
            )
        );
        assert_eq!(
            *store.kept.lock().expect("the lock"),
            [(
                "PLUGIN_GMAIL_ACCOUNT".to_owned(),
                "calendar,mail 1//refresh".to_owned()
            )]
        );
        let sent = http.sent();
        let body = String::from_utf8(sent[0].body.clone()).expect("a form");
        assert_eq!(sent[0].url, "https://auth.example.test/token");
        assert!(
            body.contains(&format!("code_verifier={}", verifier.expose())),
            "{body}"
        );
        assert!(body.contains("code=4%2Fcode"), "{body}");

        let grace_took_it = granted_to("grace@example.test", &both);
        let (tables, _, store) = gmail_tables(Vec::new(), vec![grace_took_it]);
        let Ok(CodeBegun::Ask { sign_in, .. }) = tables.begin_code_sign_in(
            "PLUGIN_GMAIL_ACCOUNT",
            &ada,
            &redirect(),
            (&state, verifier),
        ) else {
            panic!("a consent");
        };
        let refused = sign_in.finish(&callback_code("4/code"), tables.effects());
        assert!(
            matches!(
                refused,
                Err(OauthError::Unmet {
                    code: "wrong_account",
                    ..
                })
            ),
            "{refused:?}"
        );
        assert!(
            store.kept.lock().expect("the lock").is_empty(),
            "another account's grant is kept nowhere"
        );
    }

    /// A grant keeps only the parts it was asked for and the provider gave, and keeps nothing when
    /// it gave none of them; a grant that holds every part asks again for none, and a name no table
    /// declares as an authorization code asks the provider nothing.
    #[test]
    fn a_code_sign_in_asks_what_the_grant_lacks_and_keeps_what_was_given() {
        let ada = EmailAddress::new("ada@example.test").expect("an address");
        let state = State::draw(&suzatary_testkit::world::Fixed(8)).expect("a state");
        let verifier = || Verifier::draw(&suzatary_testkit::world::Fixed(7)).expect("a verifier");

        let (tables, _, store) = gmail_tables(
            Vec::new(),
            vec![granted_to(
                "ada@example.test",
                &format!("openid email {MAIL}"),
            )],
        );
        let Ok(CodeBegun::Ask { sign_in, .. }) = tables.begin_code_sign_in(
            "PLUGIN_GMAIL_ACCOUNT",
            &ada,
            &redirect(),
            (&state, verifier()),
        ) else {
            panic!("a consent");
        };
        let kept = sign_in
            .finish(&callback_code("4/code"), tables.effects())
            .expect("a part was granted");
        assert_eq!(kept.left_out, BTreeSet::from(["calendar".to_owned()]));
        assert_eq!(
            *store.kept.lock().expect("the lock"),
            [(
                "PLUGIN_GMAIL_ACCOUNT".to_owned(),
                "mail 1//refresh".to_owned()
            )]
        );

        let (tables, _, store) = gmail_tables(
            Vec::new(),
            vec![granted_to("ada@example.test", "openid email")],
        );
        let Ok(CodeBegun::Ask { sign_in, .. }) = tables.begin_code_sign_in(
            "PLUGIN_GMAIL_ACCOUNT",
            &ada,
            &redirect(),
            (&state, verifier()),
        ) else {
            panic!("a consent");
        };
        assert!(
            sign_in
                .finish(&callback_code("4/code"), tables.effects())
                .is_err()
        );
        assert!(store.kept.lock().expect("the lock").is_empty());

        let (tables, http, _) = gmail_tables(
            vec![("PLUGIN_GMAIL_ACCOUNT", "calendar,mail 1//refresh")],
            Vec::new(),
        );
        assert_eq!(
            tables.begin_code_sign_in(
                "PLUGIN_GMAIL_ACCOUNT",
                &ada,
                &redirect(),
                (&state, verifier())
            ),
            Ok(CodeBegun::Held)
        );
        assert!(
            tables
                .begin_code_sign_in(
                    "PLUGIN_GMAIL_OTHER",
                    &ada,
                    &redirect(),
                    (&state, verifier())
                )
                .is_err()
        );
        assert!(http.sent().is_empty());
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
    }

    /// A stored format: the `googlecalendar` table the plugins' README spells, with no flow, its
    /// own `read` and `calendar` and a grant it names, parses beside each of three Gmail tables.
    /// The table is found from the account of the Gmail table whose grant it names, and the
    /// account's consent begins through that grant, for the second and third table as for the first.
    #[test]
    fn a_googlecalendar_table_names_the_grant_of_its_accounts_gmail_table() {
        let numbered = |n: &str| {
            let gmail = GMAIL
                .replace("name = \"gmail\"", &format!("name = \"gmail{n}\""))
                .replace("PLUGIN_GMAIL_", &format!("PLUGIN_GMAIL{n}_"))
                // Every table of the bundle signs in as the bundle's one client.
                .replace(&format!("PLUGIN_GMAIL{n}_CLIENT_"), "PLUGIN_GMAIL_CLIENT_");
            format!(
                "{gmail}
                [[plugins]]
                name = \"googlecalendar{n}\"
                from = \"data:plugins/googlecalendar\"
                component = \"sha256:0000000000000000000000000000000000000000000000000000000000000000\"
                schema = \"sha256:1111111111111111111111111111111111111111111111111111111111111111\"
                origins = [\"https://api.example.test\"]

                [[plugins.grants]]
                name = \"PLUGIN_GMAIL{n}_ACCOUNT\"
                purpose = [\"read\"]
                parts = [\"calendar\"]
                origin = \"https://api.example.test\"
                paths = [\"/calendar/v3/\"]
                "
            )
        };
        let all: String = ["", "2", "3"].map(numbered).concat();
        let (tables, _, _) = gmail_tables(Vec::new(), Vec::new());
        let tables = Tables::new(manifests_of(&all), tables.effects().clone());
        for n in ["", "2", "3"] {
            let sync = suzatary_mail::mail::account::Sync::Plugin(ByPlugin {
                plugin: format!("gmail{n}"),
                inbox_folders: Folders::inbox(),
                kept_folders: Vec::new(),
            });
            let read_by = Provider::Google.calendar_table(&sync, tables.manifests());
            assert_eq!(
                read_by.map(|table| table.name().to_string()),
                Some(format!("googlecalendar{n}"))
            );
            let ada = EmailAddress::new("ada@example.test").expect("an address");
            let (state, verifier) = (
                State::draw(&suzatary_testkit::world::Fixed(8)).expect("a state"),
                Verifier::draw(&suzatary_testkit::world::Fixed(7)).expect("a verifier"),
            );
            let begun = tables.begin_code_sign_in(
                &format!("PLUGIN_GMAIL{n}_ACCOUNT"),
                &ada,
                &redirect(),
                (&state, verifier),
            );
            assert!(
                matches!(begun, Ok(CodeBegun::Ask { .. })),
                "{n}: {:?}",
                begun.err()
            );
        }
    }
}
