//! `suzatary plugin share-client`: a table of a bundle named otherwise than the bundle spelled its
//! authorization-code client under its own names, and every table of a bundle now signs in as the
//! bundle's one client. The verb respells those names in the instance file and copies each
//! client secret to the bundle's name where that name is unset.

use std::path::Path;

use anyhow::Context;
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
    let document: toml::Table = text.parse().context("the instance file does not read")?;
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

/// Copy the value of `name.from` to `name.to`, unless `name.to` holds one.
pub fn copy(
    name: &Respelled,
    get: &impl Fn(&str) -> Option<Secret>,
    set: &mut impl FnMut(&str, &Secret),
) -> Moved {
    match (get(&name.to), get(&name.from)) {
        (Some(_), _) => Moved::Kept,
        (None, None) => Moved::Unset,
        (None, Some(value)) => {
            set(&name.to, &value);
            Moved::Copied
        }
    }
}

/// Respell the instance file, then copy each secret; prints names and counts, never a value.
pub fn share(path: &Path) -> anyhow::Result<()> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("the instance file {} does not read", path.display()))?;
    let names = found(&text)?;
    if names.is_empty() {
        println!("plugin: no table spells a client outside its bundle's namespace");
        return Ok(());
    }
    std::fs::write(path, respelled(&text, &names))
        .with_context(|| format!("the instance file {} was not written", path.display()))?;
    let instance = Instance::open(path)?;
    let old = names.iter().fold(Settables::default(), |held, name| {
        held.join(Settables::declared(
            &name.from,
            Declaration::Plugin(name.table.clone()),
        ))
    });
    instance
        .declarations
        .declare(&old)
        .map_err(anyhow::Error::msg)?;
    let secrets = instance.secrets();
    let reason = "share a bundle's client";
    let get = |name: &str| secrets.get(name, reason).ok().flatten();
    let mut failed = Vec::new();
    let mut set = |name: &str, value: &Secret| {
        if secrets.set(name, value, reason).is_err() {
            failed.push(name.to_owned());
        }
    };
    let moved: Vec<(Moved, &Respelled)> = names
        .iter()
        .map(|name| (copy(name, &get, &mut set), name))
        .collect();
    for (moved, name) in &moved {
        println!("plugin: {} -> {}: {moved:?}", name.from, name.to);
    }
    anyhow::ensure!(
        failed.is_empty(),
        "the secret store did not take {}",
        failed.join(", ")
    );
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

    /// A migration: a second table's client moves to the bundle's names, a name already set
    /// is kept, and the table that is its bundle moves nothing.
    #[test]
    fn a_tables_client_moves_to_its_bundles_names_and_a_set_name_is_kept() {
        let names = found(TABLES).expect("tables");
        let wanted = [
            ("PLUGIN_GMAIL2_CLIENT_ID", "PLUGIN_GMAIL_CLIENT_ID"),
            ("PLUGIN_GMAIL2_CLIENT_SECRET", "PLUGIN_GMAIL_CLIENT_SECRET"),
        ];
        let spelled: Vec<(&str, &str)> = names
            .iter()
            .map(|name| (name.from.as_str(), name.to.as_str()))
            .collect();
        assert_eq!(spelled, wanted);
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
        let get = |name: &str| {
            store
                .borrow()
                .get(name)
                .map(|value| Secret::new(value.clone()))
        };
        let mut set = |name: &str, value: &Secret| {
            store
                .borrow_mut()
                .insert(name.to_owned(), value.expose().to_owned());
        };
        let moved: Vec<Moved> = names
            .iter()
            .map(|name| copy(name, &get, &mut set))
            .collect();
        assert_eq!(moved, [Moved::Copied, Moved::Kept]);
        let held = store.borrow();
        assert_eq!(held["PLUGIN_GMAIL_CLIENT_ID"], "second-id");
        assert_eq!(held["PLUGIN_GMAIL_CLIENT_SECRET"], "first-secret");
    }
}
