//! The instance text with one plugin's component digest replaced, every other byte kept.

use suzatary_services::plugin::Digest;
use toml_edit::{DocumentMut, Item};

/// `text` with the `component` of the `[[plugins]]` table named `name` set to `to`.
///
/// # Errors
/// A text that does not parse, or one with no `[[plugins]]` table of that name.
pub fn repinned(text: &str, name: &str, to: Digest) -> Result<String, String> {
    let mut doc: DocumentMut = text.parse().map_err(|failed| format!("{failed}"))?;
    let table = doc
        .get_mut("plugins")
        .and_then(Item::as_array_of_tables_mut)
        .and_then(|plugins| {
            plugins
                .iter_mut()
                .find(|plugin| plugin.get("name").and_then(Item::as_str) == Some(name))
        })
        .ok_or_else(|| format!("no [[plugins]] table named {name}"))?;
    table["component"] = toml_edit::value(to.to_string());
    Ok(doc.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_named_plugins_component_changes() {
        let was = Digest::of(b"was");
        let text = format!(
            "# kept\n[[plugins]]\nname = \"ics\"\ncomponent = \"{was}\"\n\n[[plugins]]\nname = \"other\"\ncomponent = \"{was}\"\n"
        );
        let to = Digest::of(b"now");
        let edited = repinned(&text, "ics", to).expect("a repin");
        assert_eq!(edited, text.replacen(&was.to_string(), &to.to_string(), 1));
        assert!(repinned(&text, "absent", to).is_err());
    }
}
