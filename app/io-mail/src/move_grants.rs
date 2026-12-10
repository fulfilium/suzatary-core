//! The one-time step an account takes when it moves to `sync = "plugin"`: its sign-in leaves the
//! names the old code kept it under for the names its table declares, so it stays signed in.
//!
//! A move is a stored value and the grant of the account's table that takes it. A device-code
//! slot of the token file goes to the grant whose name ends in the slot's word. A Google account's
//! refresh grant and the box's one Google client go to the table's authorization-code grant and
//! to the client names that grant declares.

use std::path::PathBuf;

use suzatary_base::capability::Secret;
use suzatary_grant::Flow;
use suzatary_health::health::plugin::{CredentialName, PluginName};
use suzatary_io_access::secrets::{Resolves, SecretError, Secretspec};
#[cfg(test)]
use suzatary_mail::mail::account::Sync;
use suzatary_mail::mail::account::{AccountName, MailAccount, Roster};
use suzatary_mail::mail::oauth::OauthError;
use suzatary_mail::mail::slot::Slot;
use suzatary_os::present::Present as _;
use suzatary_services::plugin::{Allowed, Purpose, Sends, Use as _};

use crate::tables::{Tables, slot_grant};

const ASKING: &str = "a grant moved from the token store: is its new name set";
const KEEPING: &str = "a grant moved from the token store";

/// Where a value is kept before it moves.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Was {
    /// A slot of the account's token file.
    Slot(Slot),
    /// A name of the secret store.
    Name(String),
}

impl std::fmt::Display for Was {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Was::Slot(slot) => f.write_str(slot.name()),
            Was::Name(name) => f.write_str(name),
        }
    }
}

/// One stored value of a plugin account, and the grant of its table that takes it.
#[derive(Debug)]
pub struct Move {
    account: AccountName,
    was: Was,
    table: PluginName,
    to: CredentialName,
    purpose: Purpose,
    value: Secret,
}

/// What a slot of the token file met in its table.
#[derive(Debug)]
pub enum Found {
    Move(Move),
    /// The table declares no grant that takes the slot.
    Unmatched {
        account: AccountName,
        slot: Slot,
    },
}

/// The secret store a move reads and writes.
pub trait Holds: Resolves {
    /// Sets the value under `name`.
    fn keep(&self, name: &CredentialName, value: &Secret) -> Result<(), SecretError>;
}

impl Holds for Secretspec {
    fn keep(&self, name: &CredentialName, value: &Secret) -> Result<(), SecretError> {
        self.set(name.as_str(), value, KEEPING)
    }
}

/// The token store's files, one `<account>.json` per account, which a move reads and never
/// writes.
#[derive(Debug, Clone)]
pub struct TokenFiles {
    dir: PathBuf,
}

impl TokenFiles {
    #[must_use]
    pub fn at(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// The refresh token of each slot the account's file holds, in [`Slot::ALL`] order. A file
    /// that will not parse is an error, never "no grant".
    fn kept(&self, account: &MailAccount) -> Result<Vec<(Slot, Secret)>, OauthError> {
        let unreadable = |why: String| OauthError::Unreadable {
            step: "stored grant",
            why,
        };
        let path = self.dir.join(format!("{}.json", account.slug()));
        let Some(text) = std::fs::read_to_string(path)
            .present()
            .map_err(|error| unreadable(error.to_string()))?
        else {
            return Ok(Vec::new());
        };
        let file: serde_json::Value =
            serde_json::from_str(&text).map_err(|error| unreadable(error.to_string()))?;
        Ok(Slot::ALL
            .into_iter()
            .filter_map(|slot| {
                let token = file.get(slot.name())?.get("refresh_token")?.as_str()?;
                Some((slot, Secret::new(token)))
            })
            .collect())
    }
}

/// What a Google account holds under the box's own names, each as a move to the names of the
/// table's authorization-code grant: the account's refresh grant to the grant's name, and the
/// client to the names the grant declares for it. A table with no such grant, or a name not set,
/// gives none.
fn google_moves(
    account: AccountName,
    mail: &MailAccount,
    table: &Allowed,
    store: &dyn Resolves,
) -> Result<Vec<Move>, SecretError> {
    let Some((grant, code)) = table.grants().find_map(|grant| match grant.flow() {
        Flow::AuthCode(code) => Some((grant, code)),
        Flow::Password | Flow::DeviceCode(_) | Flow::JwtBearer(_) => None,
    }) else {
        return Ok(Vec::new());
    };
    let (client_id, client_secret) = code.client();
    let mut moves = Vec::new();
    for (old, to) in [
        (
            suzatary_google::google::grant_name(mail.email.address()),
            grant.name(),
        ),
        (suzatary_google::google::CLIENT_ID.to_owned(), client_id),
        (
            suzatary_google::google::CLIENT_SECRET.to_owned(),
            client_secret,
        ),
    ] {
        if let Some(value) = store.get(&old, ASKING)? {
            moves.push(Move {
                account,
                was: Was::Name(old),
                table: table.name().clone(),
                to: to.clone(),
                purpose: grant.purpose(),
                value,
            });
        }
    }
    Ok(moves)
}

/// What became of one slot of the token file.
#[derive(Debug)]
pub enum Moved {
    Written(Move),
    /// The new name was already set, so nothing was written.
    AlreadyThere(Move),
    /// The table declares no grant that takes the slot, so it stays.
    Unmatched {
        account: AccountName,
        slot: Slot,
    },
}

/// Every slot found in the token file of each plugin account.
#[derive(Debug)]
pub struct Moves(Vec<Found>);

/// What became of each found slot.
#[derive(Debug)]
pub struct Report(Vec<Moved>);

#[derive(Debug, thiserror::Error)]
pub enum MoveError {
    #[error("{0}")]
    Tokens(#[from] OauthError),
    #[error("{0}")]
    Secret(#[from] SecretError),
}

impl Moves {
    /// Reads each plugin account's token file and matches its slots to its table's grants, and
    /// reads a Google account's refresh grant and client where its table declares an
    /// authorization-code grant. Nothing is written.
    ///
    /// # Errors
    /// A token file that does not read, or a name the secret store cannot read.
    pub fn plan(roster: &Roster, tables: &Tables, tokens: &TokenFiles) -> Result<Self, MoveError> {
        let mut found = Vec::new();
        for (account, mail) in roster.names() {
            let Some(by) = mail.plugin() else {
                continue;
            };
            let table = tables.of(&by.plugin);
            for (slot, value) in tokens.kept(mail)? {
                let grant = table.and_then(|table| slot_grant(table, slot).map(|g| (table, g)));
                found.push(match grant {
                    Some((table, grant)) => Found::Move(Move {
                        account,
                        was: Was::Slot(slot),
                        table: table.name().clone(),
                        to: grant.name().clone(),
                        purpose: grant.purpose(),
                        value,
                    }),
                    None => Found::Unmatched { account, slot },
                });
            }
            if let Some(table) = table {
                found.extend(
                    google_moves(account, mail, table, &*tables.effects().secrets)?
                        .into_iter()
                        .map(Found::Move),
                );
            }
        }
        Ok(Self(found))
    }

    /// Writes each value under its new name unless that name is already set, so a second run
    /// writes nothing. A failed write stops the run, and a rerun finishes it.
    ///
    /// # Errors
    /// A name the store cannot read, or a write it refuses.
    pub fn perform(self, store: &impl Holds) -> Result<Report, MoveError> {
        let mut done = Vec::new();
        for found in self.0 {
            done.push(match found {
                Found::Unmatched { account, slot } => Moved::Unmatched { account, slot },
                Found::Move(moving) => {
                    if store.get(moving.to.as_str(), ASKING)?.is_some() {
                        Moved::AlreadyThere(moving)
                    } else {
                        store.keep(&moving.to, &moving.value)?;
                        Moved::Written(moving)
                    }
                }
            });
        }
        Ok(Report(done))
    }
}

impl Report {
    /// Names and counts, one line each, and never a value.
    #[must_use]
    pub fn lines(&self) -> Vec<String> {
        let (mut written, mut there, mut unmatched) = (0, 0, 0);
        let mut lines = Vec::new();
        for moved in &self.0 {
            let (moving, how) = match moved {
                Moved::Written(moving) => {
                    written += 1;
                    (moving, "written")
                }
                Moved::AlreadyThere(moving) => {
                    there += 1;
                    (moving, "already there")
                }
                Moved::Unmatched { account, slot } => {
                    unmatched += 1;
                    lines.push(format!(
                        "{account}: {}: no declared grant takes this slot, so it stays",
                        slot.name()
                    ));
                    continue;
                }
            };
            lines.push(format!(
                "{}: {} -> {}: {how}",
                moving.account, moving.was, moving.to
            ));
            if moving.was == Was::Slot(Slot::Calendar) && !Sends::within(moving.purpose) {
                lines.push(format!(
                    "{} of table {} is not declared for send; a tapped calendar write is refused",
                    moving.to, moving.table
                ));
            }
        }
        lines.push(format!(
            "move-grants: {written} written, {there} already there, {unmatched} unmatched"
        ));
        lines
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::sync::Mutex;

    use suzatary_google::calendar::Provider;
    use suzatary_mail::mail::account::{ByPlugin, MailAccount};
    use suzatary_mail::mail::account_email::AccountEmail;
    use suzatary_mail::mail::folders::Folders;
    use suzatary_plugin::{Effects, Keeps, Rotated, Wall};
    use suzatary_services::plugin::Manifest;

    use super::*;

    #[derive(Default)]
    struct Store(Mutex<BTreeMap<String, String>>);

    impl Resolves for Store {
        fn get(&self, name: &str, _: &str) -> Result<Option<Secret>, SecretError> {
            let held = self.0.lock().expect("not poisoned");
            Ok(held.get(name).map(|value| Secret::new(value.as_str())))
        }
    }

    impl Keeps for Store {
        fn keep(&self, _: Rotated) -> Result<(), SecretError> {
            Ok(())
        }
    }

    impl Holds for Store {
        fn keep(&self, name: &CredentialName, value: &Secret) -> Result<(), SecretError> {
            let mut held = self.0.lock().expect("not poisoned");
            held.insert(name.to_string(), value.expose().to_owned());
            Ok(())
        }
    }

    fn table(grants: &[(&str, &str)]) -> String {
        let grants = grants.iter().map(|(word, purpose)| {
            format!(
                r#"
                [[plugins.grants]]
                name = "PLUGIN_MICROSOFT_{word}"
                flow = {{ kind = "device-code", token = "https://login.example.test/token", device = "https://login.example.test/devicecode", client-id = "client-1", scope = "mail" }}
                purpose = {purpose}
                origin = "https://graph.example.test"
                paths = ["/v1.0/me/"]
                "#
            )
        });
        let plugin = r#"
            [[plugins]]
            name = "microsoft"
            from = "data:plugins/microsoft"
            component = "sha256:0000000000000000000000000000000000000000000000000000000000000000"
            schema = "sha256:1111111111111111111111111111111111111111111111111111111111111111"
            origins = ["https://graph.example.test"]
            "#;
        std::iter::once(plugin.to_owned()).chain(grants).collect()
    }

    /// A Google bundle's table: one authorization-code grant, and the client names it declares.
    const GOOGLE: &str = r#"
        [[plugins]]
        name = "google"
        from = "data:plugins/gmail"
        component = "sha256:0000000000000000000000000000000000000000000000000000000000000000"
        schema = "sha256:1111111111111111111111111111111111111111111111111111111111111111"
        origins = ["https://gmail.example.test"]

        [[plugins.grants]]
        name = "PLUGIN_GOOGLE_GRANT"
        purpose = ["read", "send"]
        parts = ["mail"]
        origin = "https://gmail.example.test"
        paths = ["/gmail/"]
        [plugins.grants.flow]
        kind = "auth-code"
        authorize = "https://auth.example.test/authorize"
        token = "https://auth.example.test/token"
        client-id = "PLUGIN_GOOGLE_CLIENT_ID"
        client-secret = "PLUGIN_GOOGLE_CLIENT_SECRET"
        [[plugins.grants.flow.parts]]
        name = "mail"
        sentence = "its mail"
        scopes = ["https://mail.example.test/mail"]
    "#;

    fn manifests(text: &str) -> Vec<Manifest> {
        #[derive(serde::Deserialize)]
        struct Instance {
            #[serde(deserialize_with = "suzatary_services::plugin::manifests")]
            plugins: Vec<Manifest>,
        }
        toml::from_str::<Instance>(text).expect("a table").plugins
    }

    fn plugin_account(name: &str, plugin: &str) -> MailAccount {
        MailAccount {
            email: AccountEmail::new(&format!("{name}@example.test")).expect("an address"),
            subdir: name.to_owned(),
            sync: Sync::Plugin(ByPlugin {
                plugin: plugin.to_owned(),
                inbox_folders: Folders::inbox(),
                kept_folders: Vec::new(),
            }),
        }
    }

    /// A device-code table whose account's calendar is Google's: it declares the Google
    /// authorization-code grant, for the calendar part alone, and a `googlecalendar` table names it
    /// as it names a Gmail table's grant.
    const OUTLOOK: &str = r#"
        [[plugins]]
        name = "outlook"
        from = "data:plugins/microsoftmail"
        component = "sha256:0000000000000000000000000000000000000000000000000000000000000000"
        schema = "sha256:1111111111111111111111111111111111111111111111111111111111111111"
        origins = ["https://graph.example.test", "https://calendar.example.test"]

        [[plugins.grants]]
        name = "PLUGIN_OUTLOOK_IMAP"
        purpose = ["read"]
        origin = "https://graph.example.test"
        paths = ["/v1.0/me/"]
        [plugins.grants.flow]
        kind = "device-code"
        token = "https://login.example.test/token"
        device = "https://login.example.test/devicecode"
        client-id = "client-1"
        scope = "mail"

        [[plugins.grants]]
        name = "PLUGIN_OUTLOOK_GOOGLE"
        purpose = ["read"]
        parts = ["calendar"]
        origin = "https://calendar.example.test"
        paths = ["/calendar/v3/"]
        [plugins.grants.flow]
        kind = "auth-code"
        authorize = "https://auth.example.test/authorize"
        token = "https://auth.example.test/token"
        client-id = "PLUGIN_OUTLOOK_CLIENT_ID"
        client-secret = "PLUGIN_OUTLOOK_CLIENT_SECRET"
        [[plugins.grants.flow.parts]]
        name = "calendar"
        sentence = "its calendars"
        scopes = ["https://calendar.example.test/calendar"]

        [[plugins]]
        name = "outlookcalendar"
        from = "data:plugins/googlecalendar"
        component = "sha256:0000000000000000000000000000000000000000000000000000000000000000"
        schema = "sha256:1111111111111111111111111111111111111111111111111111111111111111"
        origins = ["https://calendar.example.test"]

        [[plugins.grants]]
        name = "PLUGIN_OUTLOOK_GOOGLE"
        purpose = ["read"]
        parts = ["calendar"]
        origin = "https://calendar.example.test"
        paths = ["/calendar/v3/"]
    "#;

    /// What the old code kept: the box's one Google client, and one refresh grant for each Google
    /// calendar, Grace's with mail and Alan's with calendars alone.
    fn old_names() -> BTreeMap<String, String> {
        [
            ("GOOGLE_CLIENT_ID", "client-1"),
            ("GOOGLE_CLIENT_SECRET", "client-secret-1"),
            (
                "GOOGLE_GRANT_GRACE_AT_EXAMPLE_TEST",
                "mail,calendar 1//grace-refresh",
            ),
            (
                "GOOGLE_GRANT_ALAN_AT_EXAMPLE_TEST",
                "calendar 1//alan-refresh",
            ),
        ]
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .into()
    }

    /// The names the move writes, each with the value it took from the old names.
    fn new_names() -> [(&'static str, &'static str); 9] {
        [
            ("PLUGIN_GOOGLE_GRANT", "mail,calendar 1//grace-refresh"),
            ("PLUGIN_GOOGLE_CLIENT_ID", "client-1"),
            ("PLUGIN_GOOGLE_CLIENT_SECRET", "client-secret-1"),
            ("PLUGIN_OUTLOOK_GOOGLE", "calendar 1//alan-refresh"),
            ("PLUGIN_OUTLOOK_CLIENT_ID", "client-1"),
            ("PLUGIN_OUTLOOK_CLIENT_SECRET", "client-secret-1"),
            ("PLUGIN_MICROSOFT_IMAP", "0.imap-refresh"),
            ("PLUGIN_MICROSOFT_SMTP", "0.smtp-refresh"),
            ("PLUGIN_MICROSOFT_CALENDAR", "0.calendar-refresh"),
        ]
    }

    /// A migration of a stored format: a Microsoft account's three grants and a Google account's
    /// refresh grant and client arrive under the table's names with the same values, so do the
    /// Google grant and client of an account whose mail table is a device-code table, under the
    /// grant that table declares and its `googlecalendar` table names. The old names and the
    /// token file are untouched, and a second run writes nothing.
    #[test]
    fn the_grants_move_once_and_the_token_file_stays() {
        let declared = manifests(&format!(
            "{}{GOOGLE}{OUTLOOK}",
            table(&[
                ("IMAP", r#"["read"]"#),
                ("SMTP", r#"["send"]"#),
                ("CALENDAR", r#"["read"]"#),
            ])
        ));
        let dir = tempfile::tempdir().expect("a scratch directory");
        let account = plugin_account("ada", "microsoft");
        let stored = |slot: &str| {
            format!(r#""{slot}": {{"refresh_token": "0.{slot}-refresh", "granted": "2026-11-01"}}"#)
        };
        let file = dir.path().join(format!("{}.json", account.slug()));
        let text = format!(
            r#"{{"version": 1, "email": "ada@example.test", "authority": "organizations", {}, {}, {}}}"#,
            stored("imap"),
            stored("smtp"),
            stored("calendar")
        );
        std::fs::write(&file, &text).expect("a token file");

        let (google, outlook) = (
            plugin_account("grace", "google"),
            plugin_account("alan", "outlook"),
        );
        let calendar_sync = outlook.sync.clone();
        let roster = Roster::new(vec![account, google, outlook]).expect("a roster");
        let tokens = TokenFiles::at(dir.path());
        let old = old_names();
        let store = std::sync::Arc::new(Store(Mutex::new(old.clone())));
        let tables = Tables::new(
            declared,
            Effects {
                http: std::sync::Arc::new(suzatary_io_access::http::Scripted::always(Err(
                    suzatary_io_access::http::HttpError::NotSent("offline".to_owned()),
                ))),
                secrets: store.clone(),
                wall: Wall::System,
            },
        );
        let run = || {
            Moves::plan(&roster, &tables, &tokens)
                .expect("a plan")
                .perform(&*store)
                .expect("a report")
        };

        let first = run().lines();
        let kept = store.0.lock().expect("not poisoned").clone();
        let moved = new_names().map(|(name, value)| (name.to_owned(), value.to_owned()));
        let expected: BTreeMap<String, String> = old.into_iter().chain(moved).collect();
        assert_eq!(kept, expected);
        assert!(
            first
                .last()
                .is_some_and(|line| line.contains("9 written, 0 already"))
        );
        assert!(
            first
                .iter()
                .any(|line| line.contains("PLUGIN_MICROSOFT_CALENDAR of table microsoft")),
            "a calendar grant declared for read alone is named: {first:?}"
        );
        let read_by = Provider::Google.calendar_table(&calendar_sync, tables.manifests());
        assert_eq!(
            read_by.map(|table| table.name().as_str()),
            Some("outlookcalendar")
        );

        let second = run().lines();
        assert_eq!(*store.0.lock().expect("not poisoned"), kept);
        assert!(
            second
                .last()
                .is_some_and(|line| line.contains("0 written, 9 already"))
        );
        assert_eq!(std::fs::read_to_string(&file).expect("the file"), text);
        let everything = format!("{first:?}{second:?}");
        assert!(!everything.contains("refresh"), "a line names a value");
    }
}
