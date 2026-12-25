//! A failure's subject: the thing that fails and the day its unbroken run of failures began,
//! written as the id of the todo that notes it, so a stored card says both.

use chrono::NaiveDate;

const PREFIX: &str = "failing";
const DAY: &str = "%Y%m%d";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Episode {
    /// The letters and digits of the thing's name, lowercased.
    thing: String,
    since: NaiveDate,
}

impl Episode {
    /// `None` for a name with no ASCII letter or digit. Case, spaces and punctuation are not part
    /// of a name.
    #[must_use]
    pub fn new(name: &str, since: NaiveDate) -> Option<Self> {
        let thing: String = name
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .map(|c| c.to_ascii_lowercase())
            .take(24)
            .collect();
        (!thing.is_empty()).then_some(Self { thing, since })
    }

    #[must_use]
    pub fn todo_id(&self) -> String {
        format!("{PREFIX}{}d{}", self.thing, self.since.format(DAY))
    }

    /// The episode `id` notes, when it is one's id.
    #[must_use]
    pub fn of(id: &str) -> Option<Self> {
        let (thing, day) = id.strip_prefix(PREFIX)?.rsplit_once('d')?;
        let since = NaiveDate::parse_from_str(day, DAY).ok()?;
        Self::new(thing, since).filter(|episode| episode.todo_id() == id)
    }

    #[must_use]
    pub fn since(&self) -> NaiveDate {
        self.since
    }

    /// Whether a no to `asked`, a card filed on the day `on`, answers this failure too: the same
    /// thing, and no run that began after the person was asked. A thing mended and failing again
    /// begins a later run, so a no never silences it for good.
    #[must_use]
    pub fn answered_by(&self, asked: &Episode, on: NaiveDate) -> bool {
        self.same_thing(asked) && (self.since == asked.since || self.since <= on)
    }

    #[must_use]
    pub fn same_thing(&self, other: &Episode) -> bool {
        self.thing == other.thing
    }
}
