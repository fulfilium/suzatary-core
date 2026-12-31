//! `suzatary plugin calendar-copies`: counts that tell apart, on a live store, why one thing
//! could show on two lines.

use std::path::Path;

use suzatary_io_chains::calendar::Clocked;

use crate::instance::Instance;

/// # Errors
/// The instance or a store does not read.
pub(super) fn print(path: &Path) -> anyhow::Result<()> {
    let instance = Instance::open(path)?;
    let calendar = Clocked::new(instance.plugins.stores(), instance.persona.zone).read()?;
    let likeness = calendar.likeness();
    for (what, count) in [
        ("copies", likeness.copies),
        ("lines", likeness.lines),
        ("unread writes", calendar.unread()),
        (
            "occurrences two calendars carry",
            likeness.occurrences_in_two_calendars,
        ),
        (
            "lines of two events in one calendar",
            likeness.lines_of_two_events_in_one_calendar,
        ),
        (
            "lines of two events across calendars",
            likeness.lines_of_two_events_across_calendars,
        ),
        (
            "lines of two original starts of one event",
            likeness.lines_of_two_starts_of_one_event,
        ),
        (
            "occurrences that disagree",
            likeness.occurrences_that_disagree,
        ),
        (
            "times and titles still on two lines",
            likeness.times_and_titles_on_two_lines,
        ),
        (
            "of those, cancelled beside standing",
            likeness.cancelled_beside_standing,
        ),
    ] {
        println!("{what}: {count}");
    }
    Ok(())
}
