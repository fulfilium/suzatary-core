//! `suzatary plugin compare`: an account's table run on the routine ask, held beside the account's
//! maildir. It lands nothing and keeps no cursor, state or message; the plan asks for it before a
//! mail account moves to a plugin.

use std::path::Path;

use anyhow::{Context, bail};
use suzatary_base::capability::Clock as _;
use suzatary_io_local::clock::SystemClock;
use suzatary_io_mail::compare::Comparison;
use suzatary_io_mail::plugged;
use suzatary_mail::mail::account::{MailAccount, Sync};
use suzatary_mail::mail::imap::window_start;
use suzatary_plugin::land::Mailbox;
use suzatary_plugin::{Ask, Pulled};

use super::mailboxes::Deployed;
use crate::instance::Instance;

/// Print each declared leaf's counts, and fail when the two sets differ.
///
/// # Errors
/// No such account, an account not on `sync = "plugin"`, a run that failed or whose answer the
/// provenance law refuses, an unreadable maildir, or sets that differ.
pub fn compare(path: &Path, address: &str) -> anyhow::Result<()> {
    let instance = Instance::open(path)?;
    let account = (instance.mail.accounts.named(address))
        .with_context(|| format!("no account {address} in {}", instance.path.display()))?;
    let Sync::Plugin(by) = &account.sync else {
        bail!(
            "account {address} is not on sync = \"plugin\" in {}",
            instance.path.display()
        );
    };
    let today = instance
        .persona
        .zone
        .day(prodrome_data::instant::instant_of(SystemClock.now()));
    let since = window_start(today);
    let root = &instance.mail.root;
    let pulled = plugged::ask(
        &Deployed::of(&instance),
        (account, by),
        &Ask::Routine(since),
        None,
    )
    .map_err(anyhow::Error::msg)?;
    let comparison = beside(pulled, account, (root, since))?;
    print!("{comparison}");
    if comparison.equal() {
        Ok(())
    } else {
        bail!("the plugin's answer and the maildir differ")
    }
}

/// What `pulled`, the answer to `account`'s routine ask from `since`, holds beside the maildir under
/// `root`, after the law that lands it.
///
/// # Errors
/// As [`compare`].
pub fn beside(
    pulled: Pulled,
    account: &MailAccount,
    (root, since): (&Path, chrono::NaiveDate),
) -> anyhow::Result<Comparison> {
    let mailbox = Mailbox::of(root, account);
    let admitted = pulled.admit(&mailbox)?;
    let leaves: Vec<String> = (account.inbox_folders().iter())
        .chain(account.kept_folders())
        .cloned()
        .collect();
    Ok(Comparison::of(
        &admitted.batch,
        (&root.join(&account.subdir), &leaves),
        since,
    )?)
}
