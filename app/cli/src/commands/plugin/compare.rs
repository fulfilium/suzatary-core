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
use suzatary_plugin::{Answer as _, Ask, Pulled};

use super::mailboxes::Deployed;
use crate::instance::Instance;

/// The most calls of the routine ask a compare makes: a sync reaches every message by repeating it.
const CALLS: usize = 1000;

/// Print each declared leaf's counts, and fail when the two sets differ.
///
/// A failed call is asked again after a minute with the same cursor, up to 5 in a row; only
/// answered calls count against [`CALLS`].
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
    let mailboxes = Deployed::of(&instance);
    let mut answers = Vec::new();
    let mut cursor: Option<Vec<u8>> = None;
    let mut asked = 0;
    let mut failed_in_a_row = 0;
    while answers.len() < CALLS {
        asked += 1;
        let pulled = match plugged::ask(
            &mailboxes,
            (account, by),
            &Ask::Routine(since),
            cursor.as_deref(),
        ) {
            Ok(pulled) => pulled,
            Err(words) => {
                failed_in_a_row += 1;
                if failed_in_a_row == FAILED_IN_A_ROW {
                    return Err(anyhow::Error::msg(words));
                }
                eprintln!(
                    "call {asked} failed ({words}); asking again in {} s",
                    PAUSE.as_secs()
                );
                std::thread::sleep(PAUSE);
                continue;
            }
        };
        failed_in_a_row = 0;
        if pulled.count() == 0 {
            let comparison = beside(answers, account, (root, since))?;
            print!("{comparison}");
            if !comparison.equal() {
                bail!("the plugin's answers and the maildir differ");
            }
            return Ok(());
        }
        cursor = Some(pulled.cursor().to_vec());
        answers.push(pulled);
    }
    bail!("the plugin still answered messages after {CALLS} calls")
}

/// The failed calls in a row after which a compare gives up.
const FAILED_IN_A_ROW: usize = 5;

/// The wait before a failed call is asked again, as the routine sync's next tick does on a longer clock.
const PAUSE: std::time::Duration = std::time::Duration::from_mins(1);

/// What `answers`, the calls of `account`'s routine ask from `since` to its end, hold beside the
/// maildir under `root`, after the law that lands each.
///
/// # Errors
/// As [`compare`].
pub fn beside(
    answers: Vec<Pulled>,
    account: &MailAccount,
    (root, since): (&Path, chrono::NaiveDate),
) -> anyhow::Result<Comparison> {
    let mailbox = Mailbox::of(root, account);
    let admitted = (answers.into_iter())
        .map(|pulled| pulled.admit(&mailbox))
        .collect::<Result<Vec<_>, _>>()?;
    let leaves: Vec<String> = account
        .served_folders()
        .map(|(leaf, _)| leaf.clone())
        .collect();
    Ok(Comparison::of(
        admitted.iter().map(|admitted| &admitted.batch),
        (&root.join(&account.subdir), &leaves),
        since,
    )?)
}
