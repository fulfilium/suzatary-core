//! The calendar's days as `reading`'s page and as plain text.

use suzatary_todo::reading::{CalendarDay, CalendarPage, CalendarRow};

#[must_use]
pub fn calendar(days: &[super::Day]) -> CalendarPage {
    CalendarPage {
        days: days
            .iter()
            .map(|day| CalendarDay {
                heading: day.date.format("%A %-d %B").to_string(),
                entries: day.entries.iter().map(calendar_row).collect(),
            })
            .collect(),
    }
}

fn calendar_row(entry: &super::Entry) -> CalendarRow {
    let status = entry.status().as_str();
    let place = entry.place();
    let events = entry.events();
    CalendarRow {
        time: entry.time(),
        title: entry.title().to_owned(),
        place: (!place.is_empty()).then(|| place.to_owned()),
        calendars: entry.calendars().into_iter().map(str::to_owned).collect(),
        status: status.to_owned(),
        notes: (status != "confirmed")
            .then(|| status.to_owned())
            .into_iter()
            .chain((events > 1).then(|| format!("{events} matching events")))
            .chain(entry.disagrees.then(|| "the copies disagree".to_owned()))
            .collect(),
    }
}

/// The page's rows as lines of text.
#[must_use]
pub fn calendar_text(days: &[super::Day]) -> String {
    calendar(days)
        .days
        .iter()
        .map(|day| {
            let lines: Vec<String> = day.entries.iter().map(line).collect();
            if lines.is_empty() {
                format!("{}\n  nothing", day.heading)
            } else {
                format!("{}\n{}", day.heading, lines.join("\n"))
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}

fn line(row: &CalendarRow) -> String {
    let place = row
        .place
        .as_ref()
        .map_or_else(String::new, |place| format!(", {place}"));
    let notes = if row.notes.is_empty() {
        String::new()
    } else {
        format!(" ({})", row.notes.join("; "))
    };
    format!(
        "  {} {}{place}{notes} [{}]",
        row.time,
        row.title,
        row.calendars.join(", ")
    )
}
