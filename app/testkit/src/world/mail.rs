//! The mailboxes every suite names: Ada at `example.test`, and a plugin account in a subdirectory.

use suzatary_mail::mail::account::{ByPlugin, MailAccount, Sync};
use suzatary_mail::mail::account_email::AccountEmail;
use suzatary_mail::mail::address::EmailAddress;
use suzatary_mail::mail::folders::Folders;

#[must_use]
pub fn ada_address() -> EmailAddress {
    EmailAddress::new("ada@example.test").expect("an address")
}

#[must_use]
pub fn account_email(name: &str) -> AccountEmail {
    AccountEmail::new(&format!("{name}@example.test")).expect("an address")
}

#[must_use]
pub fn plugged(email: &str, subdir: &str) -> MailAccount {
    MailAccount {
        email: AccountEmail::new(email).expect("a lower-case address"),
        subdir: subdir.to_owned(),
        sync: Sync::Plugin(ByPlugin {
            plugin: format!("table-{subdir}"),
            inbox_folders: Folders::inbox(),
            kept_folders: Vec::new(),
        }),
    }
}
