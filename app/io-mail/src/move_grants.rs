//! The one-time step an account takes when it moves to `sync = "plugin"`: its device-code grants
//! leave the token store's file for the names its table declares, so it stays signed in.

use std::path::PathBuf;

use suzatary_base::capability::Secret;
use suzatary_health::health::plugin::{CredentialName, PluginName};
use suzatary_io_access::secrets::{Resolves, SecretError, Secretspec};
#[cfg(test)]
use suzatary_mail::mail::account::Sync;
use suzatary_mail::mail::account::{AccountName, MailAccount, Roster};
use suzatary_mail::mail::oauth::OauthError;
use suzatary_mail::mail::slot::Slot;
use suzatary_os::present::Present as _;
use suzatary_services::plugin::{Purpose, Sends, Use as _};

use crate::tables::{Tables, slot_grant};

const ASKING: &str = "a grant moved from the token store: is its new name set";
const KEEPING: &str = "a grant moved from the token store";

/// One slot of a plugin account's token file, and the grant of its table that takes it.
#[derive(Debug)]
pub struct Move {
    account: AccountName,
    slot: Slot,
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
    /// Reads each plugin account's token file and matches its slots to its table's grants. Nothing
    /// is written.
    ///
    /// # Errors
    /// A token file that does not read.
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
                        slot,
                        table: table.name().clone(),
                        to: grant.name().clone(),
                        purpose: grant.purpose(),
                        value,
                    }),
                    None => Found::Unmatched { account, slot },
                });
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
                moving.account,
                moving.slot.name(),
                moving.to
            ));
            if moving.slot == Slot::Calendar && !Sends::within(moving.purpose) {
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

    fn manifests(text: &str) -> Vec<Manifest> {
        #[derive(serde::Deserialize)]
        struct Instance {
            #[serde(deserialize_with = "suzatary_services::plugin::manifests")]
            plugins: Vec<Manifest>,
        }
        toml::from_str::<Instance>(text).expect("a table").plugins
    }

    /// A migration of a stored format: the three grants arrive under the table's names with the
    /// same values, the token file is untouched, and a second run writes nothing.
    #[test]
    fn the_grants_move_once_and_the_token_file_stays() {
        let declared = manifests(&table(&[
            ("IMAP", r#"["read"]"#),
            ("SMTP", r#"["send"]"#),
            ("CALENDAR", r#"["read"]"#),
        ]));
        let dir = tempfile::tempdir().expect("a scratch directory");
        let account = MailAccount {
            email: AccountEmail::new("ada@example.test").expect("an address"),
            subdir: "ada".to_owned(),
            sync: Sync::Plugin(ByPlugin {
                plugin: "microsoft".to_owned(),
                inbox_folders: Folders::inbox(),
                kept_folders: Vec::new(),
            }),
        };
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

        let roster = Roster::new(vec![account]).expect("a roster");
        let tokens = TokenFiles::at(dir.path());
        let tables = Tables::new(
            declared,
            Effects {
                http: std::sync::Arc::new(suzatary_io_access::http::Scripted::always(Err(
                    suzatary_io_access::http::HttpError::NotSent("offline".to_owned()),
                ))),
                secrets: std::sync::Arc::new(Store::default()),
                wall: Wall::System,
            },
        );
        let store = Store::default();
        let run = || {
            Moves::plan(&roster, &tables, &tokens)
                .expect("a plan")
                .perform(&store)
                .expect("a report")
        };

        let first = run().lines();
        let kept = store.0.lock().expect("not poisoned").clone();
        assert_eq!(
            kept,
            BTreeMap::from([
                (
                    "PLUGIN_MICROSOFT_IMAP".to_owned(),
                    "0.imap-refresh".to_owned()
                ),
                (
                    "PLUGIN_MICROSOFT_SMTP".to_owned(),
                    "0.smtp-refresh".to_owned()
                ),
                (
                    "PLUGIN_MICROSOFT_CALENDAR".to_owned(),
                    "0.calendar-refresh".to_owned()
                ),
            ])
        );
        assert!(
            first
                .last()
                .is_some_and(|line| line.contains("3 written, 0 already"))
        );
        assert!(
            first
                .iter()
                .any(|line| line.contains("PLUGIN_MICROSOFT_CALENDAR of table microsoft")),
            "a calendar grant declared for read alone is named: {first:?}"
        );

        let second = run().lines();
        assert_eq!(*store.0.lock().expect("not poisoned"), kept);
        assert!(
            second
                .last()
                .is_some_and(|line| line.contains("0 written, 3 already"))
        );
        assert_eq!(std::fs::read_to_string(&file).expect("the file"), text);
        let everything = format!("{first:?}{second:?}");
        assert!(!everything.contains("refresh"), "a line names a value");
    }
}
