//! A failure's subject: the thing that fails and the day its unbroken run of failures began,
//! written as the id of the todo that notes it, so a stored card says both.

use chrono::NaiveDate;

const PREFIX: &str = "failing";
const DAY: &str = "%Y%m%d";
/// What a todo id's 64 characters leave beside the prefix and the day.
const NAME_CHARS: usize = 48;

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
            .take(NAME_CHARS)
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

    /// Whether `asked`, a card filed on the day `on`, asks about this failure: the same thing,
    /// and no run that began after that day. A thing mended and failing again begins a later run,
    /// so neither a waiting card nor a no holds it.
    #[must_use]
    pub fn same_run(&self, asked: &Episode, on: NaiveDate) -> bool {
        self.thing == asked.thing && (self.since == asked.since || self.since <= on)
    }
}
