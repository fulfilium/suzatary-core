//! The mailboxes every suite names: Ada at `example.test`, and a Gmail account in a subdirectory.

use suzatary_mail::mail::account::{MailAccount, Sync};
use suzatary_mail::mail::account_email::AccountEmail;
use suzatary_mail::mail::address::EmailAddress;

#[must_use]
pub fn ada_address() -> EmailAddress {
    EmailAddress::new("ada@example.test").expect("an address")
}

#[must_use]
pub fn account_email(name: &str) -> AccountEmail {
    AccountEmail::new(&format!("{name}@example.test")).expect("an address")
}

#[must_use]
pub fn gmail(email: &str, subdir: &str) -> MailAccount {
    MailAccount {
        email: AccountEmail::new(email).expect("a lower-case address"),
        subdir: subdir.to_owned(),
        sync: Sync::Gmail,
    }
}
