//! An event the owner's tap writes to an account's own calendar, whichever provider keeps it.

use prodrome_data::literal::{Datetime, Value, print_literal};
use suzatary_base::effect_name::EffectName;
use suzatary_mail::mail::address::EmailAddress;

use super::When;

/// An event's title, as a card shows it and the tap writes it: one line, at most 200
/// characters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EventTitle(String);

impl EventTitle {
    pub fn parse(text: &str) -> Result<Self, String> {
        let text = text.trim();
        if text.is_empty() {
            return Err("an event needs a title".to_owned());
        }
        if text.chars().count() > 200 || text.chars().any(char::is_control) {
            return Err("an event's title is one line of at most 200 characters".to_owned());
        }
        Ok(Self(text.to_owned()))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// An event to write to the account's own calendar, on a tap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewEvent {
    pub title: EventTitle,
    pub when: When,
    /// Where, `""` for nowhere in particular.
    pub place: String,
    /// Whom a Google calendar invites, each once, in the order given. Empty: nobody, and no
    /// video link.
    pub attendees: Vec<EmailAddress>,
}

impl NewEvent {
    /// An event, its place held to one line of at most 200 characters.
    pub fn new(title: &str, when: When, place: &str) -> Result<Self, String> {
        let place = place.trim();
        if place.chars().count() > 200 || place.chars().any(char::is_control) {
            return Err("an event's place is one line of at most 200 characters".to_owned());
        }
        Ok(Self {
            title: EventTitle::parse(title)?,
            when,
            place: place.to_owned(),
            attendees: Vec::new(),
        })
    }

    /// This event with `attendees` invited, a repeated address kept once.
    #[must_use]
    pub fn inviting(mut self, attendees: impl IntoIterator<Item = EmailAddress>) -> Self {
        for attendee in attendees {
            if !self.attendees.contains(&attendee) {
                self.attendees.push(attendee);
            }
        }
        self
    }

    #[must_use]
    pub fn sentence(&self) -> String {
        let when = match self.when {
            When::Timed { start, end } => format!(
                "{} to {} UTC",
                suzatary_base::day::instant_text(start),
                end.format("%H:%M")
            ),
            When::AllDay { start, end } if end == start.succ_opt().unwrap_or(end) => {
                format!("all day on {start}")
            }
            When::AllDay { start, end } => {
                format!("all day from {start} to {}", end.pred_opt().unwrap_or(end))
            }
        };
        let place = if self.place.is_empty() {
            String::new()
        } else {
            format!(", at {}", self.place)
        };
        let invited = if self.attendees.is_empty() {
            String::new()
        } else {
            let who: Vec<&str> = self.attendees.iter().map(EmailAddress::as_str).collect();
            format!(", inviting {} with a Google Meet link", who.join(", "))
        };
        format!("“{}”, {when}{place}{invited}", self.title.as_str())
    }

    /// The object that asks a calendar sink to insert this event, as `event.schema` spells it,
    /// printed at `at`. `event` is its key and the provider's id for it, so a second insert of
    /// the same tap writes no second event, and the read-back finds it by that id.
    #[must_use]
    pub fn object(&self, event: &EffectName, at: Datetime) -> Vec<u8> {
        let attendees = (self.attendees.iter())
            .map(|attendee| Value::str(attendee.as_str()))
            .collect();
        let fields = [
            ("event", Value::str(event.as_str())),
            ("at", Value::Datetime(at)),
            ("actor", Value::str(ACTOR)),
            ("title", Value::str(self.title.as_str())),
            ("when", Value::str(self.when.print())),
            ("place", Value::str(&self.place)),
            ("attendees", Value::Tuple(attendees)),
        ];
        let fields = fields.map(|(name, value)| (name.to_owned(), value));
        print_literal(&Value::call("Inserted", fields.into())).into_bytes()
    }
}

/// The text of `app/wit/schemas/event.schema`: the event a calendar sink's `render` reads.
pub const SINK_SCHEMA: &str = include_str!("../../../wit/schemas/event.schema");

/// The `actor` of every insert object, which the schema requires of an event.
const ACTOR: &str = "box";

/// The text form a page and a stored act read, `{title, when, place}`, `when` as the calendar's
/// store spells a span.
#[derive(serde::Serialize, serde::Deserialize)]
struct Spelled {
    title: String,
    when: String,
    place: String,
    /// An act stored before invitations has none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    attendees: Vec<EmailAddress>,
}

impl serde::Serialize for NewEvent {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        Spelled {
            title: self.title.as_str().to_owned(),
            when: self.when.print(),
            place: self.place.clone(),
            attendees: self.attendees.clone(),
        }
        .serialize(serializer)
    }
}

// Read through `new`, so a stored act names only an event the constructor admits.
impl<'de> serde::Deserialize<'de> for NewEvent {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let spelled = Spelled::deserialize(deserializer)?;
        let when = When::parse(&spelled.when).map_err(serde::de::Error::custom)?;
        Self::new(&spelled.title, when, &spelled.place)
            .map(|event| event.inviting(spelled.attendees))
            .map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use prodrome_data::event::{canonical, parse_event};
    use prodrome_declared::{Declaration, Declared};

    use super::*;

    /// The sink reads the object by `event.schema`, so the printer and the schema must agree
    /// field for field, the attendees' list included.
    #[test]
    fn an_insert_object_is_an_event_of_its_schema() {
        let start = chrono::NaiveDate::from_ymd_opt(2026, 10, 20)
            .and_then(|day| day.and_hms_opt(14, 0, 0))
            .expect("an instant");
        let event = NewEvent::new(
            "Dentist",
            When::timed(start, start + chrono::Duration::minutes(45)).expect("a span"),
            "Main St 4",
        )
        .expect("an event")
        .inviting([suzatary_testkit::world::mail::ada_address()]);
        let at = Datetime::new(2026, 10, 18, 7, 30, 0, 0).expect("an instant");
        let effect = EffectName::of_proposal("p0123456789abcdef0123456789abcdef");
        let bytes = event.object(&effect, at);
        let text = std::str::from_utf8(&bytes).expect("text");
        let schema = Declaration::admit(SINK_SCHEMA).expect("a lawful schema");
        let read: Declared = parse_event(&schema, text).expect("an event of the schema");
        assert_eq!(canonical(&read), text);
    }
}
