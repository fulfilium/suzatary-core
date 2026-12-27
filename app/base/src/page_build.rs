//! The build a page runs, as the address its files were loaded under names it.

/// Letters, digits, `-` and `_`, at most 64: a stamped build's id, or `dev`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageBuild(String);

impl PageBuild {
    pub fn new(text: impl Into<String>) -> Result<Self, String> {
        let text = text.into();
        let named = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
        if (1..=64).contains(&text.len()) && text.chars().all(named) {
            Ok(Self(text))
        } else {
            Err(format!(
                "a build is 1 to 64 letters, digits, - or _, got {}",
                crate::refusal::shown(&text)
            ))
        }
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
