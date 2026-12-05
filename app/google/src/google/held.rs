//! Whether an account is signed in with Google, and the name its grant is kept under.

use suzatary_mail::mail::address::EmailAddress;

use super::Scopes;

/// Whether an account is signed in with Google, and the parts its grant holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Held {
    NotSignedIn,
    Signed(Scopes),
}

/// The name an account's grant is kept under in the secret store: `GOOGLE_GRANT_` and the
/// account's maildir folder, in capitals.
#[must_use]
pub fn grant_name(account: &EmailAddress) -> String {
    format!("GOOGLE_GRANT_{}", crate::calendar::account_folder(account))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Stored name: the secret store keeps a grant under it.
    #[test]
    fn a_grant_is_kept_under_the_accounts_name() {
        let ada = EmailAddress::new("ada@example.test").expect("an address");
        assert_eq!(grant_name(&ada), "GOOGLE_GRANT_ADA_AT_EXAMPLE_TEST");
    }
}
