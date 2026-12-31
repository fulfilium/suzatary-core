//! The calendar, read in the owner's zone: the one place a calendar's UTC instants meet a day.

use chrono::NaiveDate;
use prodrome_store::store::Replica as _;
use suzatary_base::zone::Zone;
use suzatary_google::calendar::{Calendar as Reading, Day, Occurrence};
use suzatary_store::store::{StoreError, frontier};

use crate::plugin_store::PluginStore;
use suzatary_store::store::Reads as _;

/// The union of the plugin stores whose declared schema is a calendar's.
#[derive(Debug)]
pub struct Clocked {
    stores: Vec<PluginStore>,
    zone: Zone,
}

impl Clocked {
    /// The calendar over the plugin stores at `roots`, its days in `zone`; an unwritten or
    /// non-calendar store reads as no occurrences.
    #[must_use]
    pub fn new(roots: impl IntoIterator<Item = std::path::PathBuf>, zone: Zone) -> Self {
        Self {
            stores: roots.into_iter().map(PluginStore::at).collect(),
            zone,
        }
    }
}

impl Clocked {
    /// Every copy the stores hold.
    ///
    /// # Errors
    /// A store does not read.
    pub fn read(&self) -> Result<Reading, StoreError> {
        let mut read = Reading::default();
        for place in &self.stores {
            let Some(store) = place.read()? else {
                continue;
            };
            if Occurrence::reads(store.inner().schema()) {
                read.append(Reading::of(&frontier(&store.nodes()?)));
            }
        }
        Ok(read)
    }
}

impl suzatary_google::calendar::effect::Calendar for Clocked {
    fn days(&self, first: NaiveDate, count: u32) -> Result<Vec<Day>, StoreError> {
        Ok(self.read()?.days(first, count, &|utc| self.zone.wall(utc)))
    }
}

/// The id of every occurrence the plugin store at `root` holds; none for an unwritten or
/// non-calendar store.
///
/// # Errors
/// The store does not read.
pub fn held(
    root: std::path::PathBuf,
) -> Result<Vec<suzatary_google::calendar::OccurrenceId>, StoreError> {
    let Some(store) = PluginStore::at(root).read()? else {
        return Ok(Vec::new());
    };
    if !Occurrence::reads(store.inner().schema()) {
        return Ok(Vec::new());
    }
    Ok(Reading::of(&frontier(&store.nodes()?))
        .ids()
        .cloned()
        .collect())
}
