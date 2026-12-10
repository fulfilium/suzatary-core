//! `suzatary plugin compare-calendars`: the occurrences an account's Google calendars hold in the
//! reading window, counted for each calendar as the old reader reads them and as the account's
//! `googlecalendar` table reads them. It lands nothing and keeps no cursor, store or token; the
//! plan asks for it before an account's calendars move to its table.

use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use anyhow::{Context, anyhow, bail};
use chrono::{NaiveDate, NaiveDateTime};
use suzatary_base::capability::Clock as _;
use suzatary_google::calendar::{Occurrence, Provider, When, window};
use suzatary_io_local::clock::SystemClock;
use suzatary_plugin::{Budget, Host};
use suzatary_services::plugin::{Manifest, admit};

use super::{Bundles, bundled, effects, roots};
use crate::commands::calendars;
use crate::instance::Instance;

/// Print each calendar's two counts, and fail when they differ.
///
/// # Errors
/// No such account, an account no `googlecalendar` table reads, a read of either side that
/// failed, or counts that differ.
pub fn compare(path: &Path, address: &str) -> anyhow::Result<()> {
    let instance = Instance::open(path)?;
    let account = (instance.mail.accounts.named(address))
        .with_context(|| format!("no account {address} in {}", instance.path.display()))?;
    let table = (Provider::Google.calendar_table(&account.sync, &instance.plugins.manifests))
        .with_context(|| {
            format!(
                "no googlecalendar table reads the calendars of {address}: none names a grant \
                 that the account's own table declares"
            )
        })?;
    let at = prodrome_data::instant::instant_of(SystemClock.now());
    let grants = suzatary_io_mail::google::Grants::new(
        suzatary_io_mail::google::Google::new(suzatary_google::google::Endpoints::google()),
        std::sync::Arc::new(instance.secrets()),
    );
    let old = calendars::occurrences(&grants, account, at)
        .map_err(|(_, words)| anyhow!("the old reader: {words}"))?;
    let new = read_by_table(&instance, table)?;
    let comparison = Comparison::of(&old, &new, window(at));
    print!("{comparison}");
    if !comparison.equal() {
        bail!("the old reader and the table count different occurrences");
    }
    Ok(())
}

/// What `table`'s component reports in one run from no cursor, admitted as a sync admits it.
fn read_by_table(instance: &Instance, table: &Manifest) -> anyhow::Result<Vec<Occurrence>> {
    let files = bundled::Files::pinned(table, &roots(instance, &Bundles::default()))
        .map_err(anyhow::Error::msg)?;
    let host = Host::new(Budget::default()).context("starting the plugin host")?;
    let source = (host.load(table.allowed().clone(), &files.component, &files.schema))
        .map_err(|refused| anyhow!("the table's plugin was not loaded: {refused}"))?;
    let run = source.sync(&effects(instance), None);
    let synced = (run.result).map_err(|failed| anyhow!("the table's run failed: {failed}"))?;
    synced
        .items
        .iter()
        .map(|item| {
            let event = admit(source.schema(), table.name(), item)
                .map_err(|refused| anyhow!("the table's item was refused: {refused}"))?;
            Occurrence::of(&event)
                .map_err(|unread| anyhow!("the table's item is no occurrence: {unread}"))
        })
        .collect()
}

/// Each calendar's counts of the occurrences that fall in the window, by the calendar's name after
/// its plugin's namespace, since the two readers name a calendar under their own namespaces.
#[derive(Debug, PartialEq, Eq)]
struct Comparison(BTreeMap<String, Counts>);

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct Counts {
    old: usize,
    table: usize,
}

impl Comparison {
    fn of(
        old: &[Occurrence],
        table: &[Occurrence],
        window: (NaiveDateTime, NaiveDateTime),
    ) -> Self {
        let mut counted: BTreeMap<String, Counts> = BTreeMap::new();
        let mut count = |occurrences: &[Occurrence], bump: fn(&mut Counts)| {
            for occurrence in occurrences
                .iter()
                .filter(|o| overlaps(o.content.when(), window))
            {
                bump(
                    counted
                        .entry(occurrence.id.calendar().label().to_owned())
                        .or_default(),
                );
            }
        };
        count(old, |counts| counts.old += 1);
        count(table, |counts| counts.table += 1);
        Self(counted)
    }

    fn equal(&self) -> bool {
        self.0.values().all(|counts| counts.old == counts.table)
    }
}

/// Whether `when` has any time in `(from, to)`.
fn overlaps(when: &When, (from, to): (NaiveDateTime, NaiveDateTime)) -> bool {
    let midnight = |day: NaiveDate| day.and_time(chrono::NaiveTime::MIN);
    match when {
        When::Timed { start, end } => *start < to && *end > from,
        When::AllDay { start, end } => midnight(*start) < to && midnight(*end) > from,
    }
}

/// A calendar's name, masked as the mail compare masks an address: the same eight digits for the
/// same calendar on both sides, and nothing of the account in them.
fn masked(label: &str) -> String {
    use sha2::Digest as _;
    hex::encode(sha2::Sha256::digest(label.as_bytes()))[..8].to_owned()
}

impl fmt::Display for Comparison {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (label, counts) in &self.0 {
            let Counts { old, table } = counts;
            let verdict = if old == table { "" } else { "  DIFFERS" };
            writeln!(
                f,
                "calendar {}: old {old}, table {table}{verdict}",
                masked(label)
            )?;
        }
        Ok(())
    }
}
