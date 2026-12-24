use prodrome_data::literal::codec::{Constructor, Fields, Literal, Sum, read, record};
use prodrome_data::literal::{Call, ProdromeError, Value};
use suzatary_google::calendar::{NewEvent, Provider, When};
use suzatary_mail::mail::address::EmailAddress;

/// One event to write into the account's own calendar at `provider`, as the card shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalendarInsert {
    pub account: EmailAddress,
    /// Whose calendar of the account: an address may keep calendars at both.
    pub provider: Provider,
    pub event: NewEvent,
}

impl CalendarInsert {
    #[must_use]
    pub fn sentence(&self) -> String {
        format!(
            "add {} to {}'s {} calendar",
            self.event.sentence(),
            self.account,
            self.provider.label()
        )
    }
}

const GOOGLE: Constructor = ("CalendarEvent", &["account", "title", "when", "place"]);
/// A Google event that invites people. A shipped kind's fields are frozen, so an event with
/// attendees is a kind of its own, and an event without keeps printing as `CalendarEvent`.
const INVITE: Constructor = (
    "CalendarInvite",
    &["account", "title", "when", "place", "attendees"],
);
const MICROSOFT: Constructor = (
    "MicrosoftCalendarEvent",
    &["account", "title", "when", "place"],
);

// By hand: the constructor says both the provider and whether anyone is invited.
impl Sum for CalendarInsert {
    fn arm(&self) -> (Constructor, Vec<Value>) {
        let mut fields = vec![
            self.account.to_value(),
            Value::str(self.event.title.as_str()),
            Value::str(self.event.when.print()),
            Value::str(&self.event.place),
        ];
        let constructor = Self::CONSTRUCTORS[self.position()];
        if constructor == INVITE {
            fields.push(self.event.attendees.to_value());
        }
        (constructor, fields)
    }

    fn position(&self) -> usize {
        match (self.provider, self.event.attendees.is_empty()) {
            (Provider::Google, true) => 0,
            (Provider::Google, false) => 1,
            (Provider::Microsoft, _) => 2,
        }
    }

    fn from_arm(call: &mut Call) -> Result<Self, ProdromeError> {
        let provider = if call.name == MICROSOFT.0 {
            Provider::Microsoft
        } else {
            Provider::Google
        };
        let attendees: Vec<EmailAddress> = if call.name == INVITE.0 {
            read(call, "attendees", Literal::from_field)?
        } else {
            Vec::new()
        };
        let text = |call: &mut Call, field| read(call, field, String::from_field);
        let when = When::parse(&text(call, "when")?)
            .map_err(|refused| ProdromeError::invalid(refused.to_string()))?;
        let event = NewEvent::new(&text(call, "title")?, when, &text(call, "place")?)
            .map_err(ProdromeError::invalid)?;
        Ok(Self {
            account: read(call, "account", Literal::from_field)?,
            provider,
            event: event.inviting(attendees),
        })
    }
}

impl Literal for CalendarInsert {
    const CONSTRUCTORS: &'static [Constructor] = &[GOOGLE, INVITE, MICROSOFT];

    fn to_value(&self) -> Value {
        let (constructor, fields) = self.arm();
        record(constructor, fields)
    }

    fn from_value(value: Value) -> Result<Self, ProdromeError> {
        let mut fields = Fields::among(value, "CalendarInsert", Self::CONSTRUCTORS)?;
        Self::from_arm(fields.call())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stored event that no constructor of an event admits is refused.
    #[test]
    fn a_stored_event_with_no_title_is_refused() {
        let stored = |title| {
            record(
                GOOGLE,
                vec![
                    Value::str("ada@example.test"),
                    Value::str(title),
                    Value::str("2026-10-20/2026-10-21"),
                    Value::str(""),
                ],
            )
        };
        assert!(CalendarInsert::from_value(stored("Dentist")).is_ok());
        assert!(CalendarInsert::from_value(stored("")).is_err());
    }
}
