//! The instance file's text as `toml_edit` holds it, and the few changes its edits are made of: each
//! keeps every byte it does not name.

use suzatary_connect::settings::EditError;
use toml_edit::{ArrayOfTables, DocumentMut, Item, Table, TableLike, Value};

pub(super) fn parse(text: &str) -> Result<DocumentMut, EditError> {
    text.parse()
        .map_err(|failed: toml_edit::TomlError| EditError::Malformed(failed.to_string()))
}

pub(super) fn not_a(key: &str, what: &str) -> EditError {
    EditError::Malformed(format!("{key} is present but is not a {what}"))
}

pub(super) fn named(plugin: &toml_edit::Table, name: &str) -> bool {
    plugin.get("name").and_then(Item::as_str) == Some(name)
}

/// The top-level table `key`, made at the end of the file when it has none.
pub(super) fn table_mut<'d>(
    doc: &'d mut DocumentMut,
    key: &str,
) -> Result<&'d mut dyn TableLike, EditError> {
    doc.entry(key)
        .or_insert_with(toml_edit::table)
        .as_table_like_mut()
        .ok_or_else(|| not_a(key, "table"))
}

/// `[[plugins]]`, made at the end of the file when it has none.
pub(super) fn plugins_mut(doc: &mut DocumentMut) -> Result<&mut ArrayOfTables, EditError> {
    doc.entry("plugins")
        .or_insert_with(|| Item::ArrayOfTables(ArrayOfTables::new()))
        .as_array_of_tables_mut()
        .ok_or_else(|| not_a("plugins", "list of tables"))
}

/// The `[[plugins]]` table named `name`, where the file has one.
pub(super) fn plugin_mut<'d>(
    doc: &'d mut DocumentMut,
    name: &str,
) -> Option<&'d mut toml_edit::Table> {
    doc.get_mut("plugins")?
        .as_array_of_tables_mut()?
        .iter_mut()
        .find(|plugin| named(plugin, name))
}

/// Places `table` and every table under it after all that a file holds. One parsed from another
/// text keeps its place there, and would be written between the tables of this one, which would
/// then read as its own.
pub(super) fn placed_last(table: &mut Table) {
    table.set_position(usize::MAX);
    for (_, item) in table.iter_mut() {
        match item {
            Item::Table(under) => placed_last(under),
            Item::ArrayOfTables(under) => under.iter_mut().for_each(placed_last),
            Item::None | Item::Value(_) => {}
        }
    }
}

/// `table` appended to the list of tables `key` of `parent`, as that list is spelled (tables,
/// or one inline list), made as tables when absent.
pub(super) fn append(
    parent: &mut dyn TableLike,
    key: &str,
    table: toml_edit::Table,
) -> Result<(), EditError> {
    match parent.get_mut(key) {
        Some(Item::ArrayOfTables(list)) => list.push(table),
        Some(Item::Value(Value::Array(list))) => {
            list.push(Value::InlineTable(table.into_inline_table()));
        }
        Some(_) => return Err(not_a(key, "list of tables")),
        None => {
            let mut list = ArrayOfTables::new();
            list.push(table);
            parent.insert(key, Item::ArrayOfTables(list));
        }
    }
    Ok(())
}

/// Removes every table `is` picks from the list `key`; answers how many are left.
pub(super) fn take(
    parent: &mut dyn TableLike,
    key: &str,
    is: impl Fn(&dyn TableLike) -> bool,
) -> Result<usize, EditError> {
    match parent.get_mut(key) {
        Some(Item::ArrayOfTables(list)) => {
            list.retain(|held| !is(held));
            Ok(list.len())
        }
        Some(Item::Value(Value::Array(list))) => {
            list.retain(|held| !held.as_inline_table().is_some_and(|held| is(held)));
            Ok(list.len())
        }
        _ => Err(not_a(key, "list of tables")),
    }
}

/// `text` appended to the list of strings `key` of `parent`, made when absent.
pub(super) fn push(parent: &mut dyn TableLike, key: &str, text: &str) -> Result<(), EditError> {
    parent
        .entry(key)
        .or_insert(toml_edit::value(toml_edit::Array::new()))
        .as_array_mut()
        .ok_or_else(|| not_a(key, "list"))?
        .push(text);
    Ok(())
}

/// [`push`], where the list does not hold `text` already.
pub(super) fn push_once(
    parent: &mut dyn TableLike,
    key: &str,
    text: &str,
) -> Result<(), EditError> {
    let held = parent
        .get(key)
        .and_then(Item::as_array)
        .is_some_and(|list| list.iter().any(|held| held.as_str() == Some(text)));
    if held {
        return Ok(());
    }
    push(parent, key, text)
}

/// Removes every string `is` picks from the list `key`; a list left empty goes.
pub(super) fn pull(
    parent: &mut dyn TableLike,
    key: &str,
    is: impl Fn(&str) -> bool,
) -> Result<(), EditError> {
    let list = parent
        .get_mut(key)
        .and_then(Item::as_array_mut)
        .ok_or_else(|| not_a(key, "list"))?;
    list.retain(|value| !value.as_str().is_some_and(&is));
    if list.is_empty() {
        parent.remove(key);
    }
    Ok(())
}

/// [`pull`] from the top-level table `table`, which goes too when it is left empty.
pub(super) fn pull_top(
    doc: &mut DocumentMut,
    table: &str,
    key: &str,
    is: impl Fn(&str) -> bool,
) -> Result<(), EditError> {
    let held = table_mut(doc, table)?;
    pull(held, key, is)?;
    if held.is_empty() {
        doc.remove(table);
    }
    Ok(())
}
