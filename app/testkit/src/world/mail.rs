//! The mailboxes every suite names: Ada at `example.test`, and a Gmail account in a subdirectory.

use suzatary_mail::mail::account::{MailAccount, Sync};
use suzatary_mail::mail::account_email::AccountEmail;
use suzatary_mail::mail::address::EmailAddress;

/// `ada@example.test`, as an address a message names.
#[must_use]
pub fn ada_address() -> EmailAddress {
    EmailAddress::new("ada@example.test").expect("an address")
}

/// `<name>@example.test`, as an account's name.
#[must_use]
pub fn account_email(name: &str) -> AccountEmail {
    AccountEmail::new(&format!("{name}@example.test")).expect("an address")
}

/// A Gmail account for `email`, its mail kept under `subdir`.
#[must_use]
pub fn gmail(email: &str, subdir: &str) -> MailAccount {
    MailAccount {
        email: AccountEmail::new(email).expect("a lower-case address"),
        subdir: subdir.to_owned(),
        sync: Sync::Gmail,
    }
}
