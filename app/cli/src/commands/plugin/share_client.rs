//! `suzatary plugin share-client`: a table of a bundle named otherwise than the bundle spelled its
//! authorization-code client under its own names, and every table of a bundle now signs in as the
//! bundle's one client. The verb respells those names in the instance file and copies each
//! client secret to the bundle's name where that name is unset.

use std::path::Path;

use suzatary_base::capability::Secret;
use suzatary_connect::settings::{Declaration, Declares as _, Settables};
use suzatary_health::health::plugin::PluginName;
use suzatary_services::plugin::Whence;
use toml::Value;

use crate::instance::Instance;

/// One client name a table spelled in its own namespace, and the bundle's name for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Respelled {
    table: PluginName,
    from: String,
    to: String,
}

/// What became of one name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Moved {
    Copied,
    /// The bundle's name was set already, and stays as it is.
    Kept,
    /// The table's name held no value.
    Unset,
}

/// Each client name of an authorization-code grant that a table spells in its own namespace
/// while its bundle is another plugin.
///
/// # Errors
/// A text that is no TOML, or a table whose `from` does not read.
pub fn found(text: &str) -> anyhow::Result<Vec<Respelled>> {
    let document: toml::Table = text.parse()?;
    let tables = document
        .get("plugins")
        .and_then(Value::as_array)
        .map_or(&[][..], Vec::as_slice);
    let mut found = Vec::new();
    for table in tables.iter().filter_map(Value::as_table) {
        let text = |key: &str| table.get(key).and_then(Value::as_str);
        let (Some(name), Some(from)) = (text("name"), text("from")) else {
            continue;
        };
        let (table_name, bundle) = (
            PluginName::parse(name)?,
            Whence::parse(from)?.bundle().clone(),
        );
        if table_name == bundle {
            continue;
        }
        let (own, shared) = (table_name.credential_prefix(), bundle.credential_prefix());
        let flows = (table.get("grants").and_then(Value::as_array))
            .into_iter()
            .flatten()
            .filter_map(|grant| grant.get("flow")?.as_table());
        for flow in
            flows.filter(|flow| flow.get("kind").and_then(Value::as_str) == Some("auth-code"))
        {
            for key in ["client-id", "client-secret"] {
                let named = flow.get(key).and_then(Value::as_str);
                if let Some(rest) = named.and_then(|named| named.strip_prefix(&own)) {
                    found.push(Respelled {
                        table: table_name.clone(),
                        from: format!("{own}{rest}"),
                        to: format!("{shared}{rest}"),
                    });
                }
            }
        }
    }
    Ok(found)
}

/// `text` with each name respelled, every other byte kept.
#[must_use]
pub fn respelled(text: &str, names: &[Respelled]) -> String {
    names.iter().fold(text.to_owned(), |text, name| {
        text.replace(&format!("\"{}\"", name.from), &format!("\"{}\"", name.to))
    })
}

/// Copy the value of `name.from` to `name.to`, unless `name.to` holds one. A failed read or write
/// is an error, never a missing value.
pub fn copy<E>(
    name: &Respelled,
    get: &impl Fn(&str) -> Result<Option<Secret>, E>,
    set: &mut impl FnMut(&str, &Secret) -> Result<(), E>,
) -> Result<Moved, E> {
    if get(&name.to)?.is_some() {
        return Ok(Moved::Kept);
    }
    match get(&name.from)? {
        None => Ok(Moved::Unset),
        Some(value) => {
            set(&name.to, &value)?;
            Ok(Moved::Copied)
        }
    }
}

/// Run `body` with the instance file respelled. If `body` fails, the original text goes back, so
/// a second run does the whole move.
fn respelling<T>(
    path: &Path,
    text: &str,
    names: &[Respelled],
    body: impl FnOnce() -> anyhow::Result<T>,
) -> anyhow::Result<T> {
    std::fs::write(path, respelled(text, names))?;
    let done = body();
    if done.is_err() {
        std::fs::write(path, text)?;
    }
    done
}

/// The instance's own names with each table's old name, so that `copy` reads both the old name and
/// the bundle's.
fn readable(own: &Settables, names: &[Respelled]) -> Settables {
    names.iter().fold(own.clone(), |held, name| {
        held.join(Settables::declared(
            &name.from,
            Declaration::Plugin(name.table.clone()),
        ))
    })
}

/// Respell the instance file, then copy each secret; prints names and outcomes, never a value.
pub fn share(path: &Path) -> anyhow::Result<()> {
    let text = std::fs::read_to_string(path)?;
    let names = found(&text)?;
    if names.is_empty() {
        println!("plugin: no table spells a client outside its bundle's namespace");
        return Ok(());
    }
    let moved = respelling(path, &text, &names, || {
        let instance = Instance::open(path)?;
        instance
            .declarations
            .declare(&readable(&instance.settables, &names))
            .map_err(anyhow::Error::msg)?;
        let secrets = instance.secrets();
        let reason = "share a bundle's client";
        let get = |name: &str| secrets.get(name, reason);
        let mut set = |name: &str, value: &Secret| secrets.set(name, value, reason);
        names
            .iter()
            .map(|name| Ok(copy(name, &get, &mut set)?))
            .collect::<anyhow::Result<Vec<Moved>>>()
    })?;
    for (moved, name) in moved.iter().zip(&names) {
        println!("plugin: {} -> {}: {moved:?}", name.from, name.to);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::collections::BTreeMap;

    const TABLES: &str = "[[plugins]]\nname = \"gmail\"\nfrom = \"release:gmail\"\n\
        [[plugins.grants]]\nname = \"PLUGIN_GMAIL_ACCOUNT\"\n\
        flow = { kind = \"auth-code\", client-id = \"PLUGIN_GMAIL_CLIENT_ID\", client-secret = \"PLUGIN_GMAIL_CLIENT_SECRET\" }\n\
        [[plugins]]\nname = \"gmail2\"\nfrom = \"release:gmail\"\n\
        [[plugins.grants]]\nname = \"PLUGIN_GMAIL2_ACCOUNT\"\n\
        flow = { kind = \"auth-code\", client-id = \"PLUGIN_GMAIL2_CLIENT_ID\", client-secret = \"PLUGIN_GMAIL2_CLIENT_SECRET\" }\n";

    /// A migration: a second table's client moves to the bundle's names, a name already set is
    /// kept, a failed read is an error and leaves the instance file as it was, and the table that
    /// is its bundle moves nothing.
    #[test]
    fn a_tables_client_moves_to_its_bundles_names_and_a_failure_changes_nothing() {
        let names = found(TABLES).expect("tables");
        let spelled: Vec<(&str, &str)> = names
            .iter()
            .map(|name| (name.from.as_str(), name.to.as_str()))
            .collect();
        assert_eq!(
            spelled,
            [
                ("PLUGIN_GMAIL2_CLIENT_ID", "PLUGIN_GMAIL_CLIENT_ID"),
                ("PLUGIN_GMAIL2_CLIENT_SECRET", "PLUGIN_GMAIL_CLIENT_SECRET"),
            ]
        );
        assert!(!respelled(TABLES, &names).contains("GMAIL2_CLIENT"));
        let store: RefCell<BTreeMap<String, String>> = RefCell::new(
            [
                ("PLUGIN_GMAIL2_CLIENT_ID", "second-id"),
                ("PLUGIN_GMAIL2_CLIENT_SECRET", "second-secret"),
                ("PLUGIN_GMAIL_CLIENT_SECRET", "first-secret"),
            ]
            .map(|(name, value)| (name.to_owned(), value.to_owned()))
            .into(),
        );
        let get = |name: &str| -> Result<Option<Secret>, &'static str> {
            match name {
                "locked" => Err("locked"),
                _ => Ok(store
                    .borrow()
                    .get(name)
                    .map(|value| Secret::new(value.clone()))),
            }
        };
        let mut set = |name: &str, value: &Secret| {
            store
                .borrow_mut()
                .insert(name.to_owned(), value.expose().to_owned());
            Ok(())
        };
        let moved: Result<Vec<Moved>, _> = names
            .iter()
            .map(|name| copy(name, &get, &mut set))
            .collect();
        assert_eq!(moved, Ok(vec![Moved::Copied, Moved::Kept]));
        assert_eq!(store.borrow()["PLUGIN_GMAIL_CLIENT_ID"], "second-id");
        assert_eq!(store.borrow()["PLUGIN_GMAIL_CLIENT_SECRET"], "first-secret");
        let locked = Respelled {
            from: "locked".to_owned(),
            to: "PLUGIN_GMAIL_NOT_SET".to_owned(),
            ..names[0].clone()
        };
        assert_eq!(copy(&locked, &get, &mut set), Err("locked"));
        let own = Settables::declared(
            "PLUGIN_GMAIL_CLIENT_ID",
            Declaration::Plugin(names[0].table.clone()),
        );
        let held = readable(&own, &names);
        for name in ["PLUGIN_GMAIL2_CLIENT_ID", "PLUGIN_GMAIL_CLIENT_ID"] {
            assert!(held.names().contains(&name), "{name} is read");
        }
        let scratch = suzatary_testkit::scratch("share-client");
        let path = scratch.path().join("instance.toml");
        std::fs::write(&path, TABLES).expect("an instance file");
        let failed = respelling(&path, TABLES, &names, || anyhow::bail!("a copy failed"))
            as anyhow::Result<()>;
        assert!(failed.is_err());
        assert_eq!(std::fs::read_to_string(&path).expect("read"), TABLES);
        respelling(&path, TABLES, &names, || Ok(())).expect("a move");
        assert_eq!(
            std::fs::read_to_string(&path).expect("read"),
            respelled(TABLES, &names)
        );
    }
}
