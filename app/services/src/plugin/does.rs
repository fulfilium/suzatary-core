//! What a plugin does for the person: the name its connections stand under.

use suzatary_health::health::plugin::{MAX_DOES, ManifestError, PluginName};

use super::Role;

/// The placeholder a connection's label is put in.
const LABEL: &str = "{label}";

/// One line in the plugin's own words, `Notifications on your phone`, shown as text. It may hold
/// `{label}`, the word that tells one of its connections from another: `Weather for {label}`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Does(String);

impl Does {
    /// # Errors
    /// Words that are blank, over [`MAX_DOES`] bytes, on more than one line, or that hold a brace
    /// outside `{label}`, which would reach the person as written.
    pub fn parse(text: &str) -> Result<Self, ManifestError> {
        let kept = !text.trim().is_empty()
            && text.trim() == text
            && text.len() <= MAX_DOES
            && !text.contains(char::is_control)
            && !text.replace(LABEL, "").contains(['{', '}']);
        if kept {
            Ok(Self(text.to_owned()))
        } else {
            Err(ManifestError::BadDoes(text.to_owned()))
        }
    }

    /// What is known of a table whose bundle does not say: how it is used, and its name.
    #[must_use]
    pub fn by_use(table: &PluginName, role: &Role) -> Self {
        Self(match role {
            Role::Sink => format!("Sending through {table}"),
            Role::Reader(_) | Role::Source | Role::Unread => format!("Reading from {table}"),
        })
    }

    /// The words of the only connection they name, `None` where they ask for its label.
    #[must_use]
    pub fn alone(&self) -> Option<&str> {
        (!self.0.contains(LABEL)).then_some(&self.0)
    }

    /// The words of the connection labelled `label`: the label where they ask for it, else after
    /// them.
    #[must_use]
    pub fn labelled(&self, label: &str) -> String {
        self.alone().map_or_else(
            || self.0.replace(LABEL, label),
            |words| format!("{words} ({label})"),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_label_stands_where_the_words_ask_for_it_and_after_them_otherwise() {
        let does = |text: &str| Does::parse(text).expect("words");
        assert_eq!(
            does("Weather for {label}").labelled("Boston"),
            "Weather for Boston"
        );
        assert_eq!(does("Weather for {label}").alone(), None);
        let phone = does("Notifications on your phone");
        assert_eq!(phone.alone(), Some("Notifications on your phone"));
        assert_eq!(phone.labelled("Work"), "Notifications on your phone (Work)");
    }

    #[test]
    fn words_a_person_could_not_read_as_one_name_are_refused() {
        let long = "a".repeat(MAX_DOES + 1);
        for text in [
            "",
            " ",
            " a",
            "one\ntwo",
            "Weather for {place}",
            "a }",
            &long,
        ] {
            assert!(Does::parse(text).is_err(), "{text:?}");
        }
        assert!(Does::parse(&"a".repeat(MAX_DOES)).is_ok());
    }
}
