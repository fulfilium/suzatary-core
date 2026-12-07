//! The one write a tap makes to Microsoft Graph: an event into the account's default calendar,
//! signed in with the calendar grant of the account's plugin table. A token's bytes go only onto
//! the wire, never into a log or an error.

use std::sync::Arc;

use chrono::{NaiveDate, NaiveDateTime};
use suzatary_base::capability::CalendarToken;
use suzatary_base::effect_name::EffectName;
use suzatary_google::calendar::{NewEvent, When};
use suzatary_io_access::http::{Http, Req, Ureq};
use suzatary_mail::mail::oauth::Endpoints;

use crate::calendar::{Inserted, bounded};

#[derive(Clone)]
pub struct Graph {
    http: Arc<dyn Http>,
    endpoints: Endpoints,
}

impl std::fmt::Debug for Graph {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Graph")
            .field("endpoints", &self.endpoints)
            .finish_non_exhaustive()
    }
}

impl Graph {
    #[must_use]
    pub fn new(endpoints: Endpoints) -> Self {
        Self::with_http(endpoints, Arc::new(Ureq::new()))
    }

    #[must_use]
    pub fn with_http(endpoints: Endpoints, http: Arc<dyn Http>) -> Self {
        Self { http, endpoints }
    }

    /// The url an event is written to, which a grant must reach to sign it in.
    #[must_use]
    pub fn write_url(&self) -> String {
        format!("{}/me/calendar/events", self.endpoints.graph())
    }

    /// Write `event` into the account's default calendar, its `transactionId` `effect`.
    #[must_use]
    pub fn insert(&self, token: &CalendarToken, event: &NewEvent, effect: &EffectName) -> Inserted {
        Inserted::of(
            self.http.send(bounded(
                Req::json(self.write_url(), &insert_body(event, effect)),
                token.secret(),
            )),
            "Microsoft Graph",
        )
    }
}

/// `event` with `effect` as its `transactionId`, which Graph keeps so a second insert of it
/// writes no second event.
fn insert_body(event: &NewEvent, effect: &EffectName) -> serde_json::Value {
    let at = |at: NaiveDateTime| serde_json::json!({"dateTime": at.format("%Y-%m-%dT%H:%M:%S").to_string(), "timeZone": "UTC"});
    let midnight = |day: NaiveDate| at(day.and_time(chrono::NaiveTime::MIN));
    let (start, end, all_day) = match event.when {
        When::Timed { start, end } => (at(start), at(end), false),
        When::AllDay { start, end } => (midnight(start), midnight(end), true),
    };
    let mut body = serde_json::json!({
        "transactionId": effect.as_str(),
        "subject": event.title.as_str(),
        "isAllDay": all_day,
        "start": start,
        "end": end,
    });
    if !event.place.is_empty() {
        body["location"] = serde_json::json!({"displayName": event.place});
    }
    body
}

#[cfg(test)]
mod tests {
    use suzatary_base::capability::Secret;
    use suzatary_io_access::http::{HttpError, Resp, Scripted};

    use super::*;

    fn token() -> CalendarToken {
        CalendarToken::from_refresh(Secret::new("EwB-fake-access"))
    }

    #[test]
    fn an_insert_says_whether_it_may_have_gone() {
        let event = NewEvent::new(
            "Dentist",
            When::parse("2026-10-20/2026-10-21").expect("a span"),
            "",
        )
        .expect("an event");
        let answering = |answer: Result<Resp, HttpError>| {
            Graph::with_http(
                Endpoints::microsoft(),
                Arc::new(Scripted::answering(vec![answer])),
            )
            .insert(
                &token(),
                &event,
                &EffectName::of_proposal("p0123456789abcdef0123456789abcdef"),
            )
        };
        assert_eq!(answering(Ok(Resp::new(201, "{}"))), Inserted::Done);
        assert!(matches!(
            answering(Ok(Resp::new(403, "{}"))),
            Inserted::NotSent(_)
        ));
        assert!(matches!(
            answering(Err(HttpError::Lost("reset".to_owned()))),
            Inserted::Unknown(_)
        ));
    }

    #[test]
    fn an_event_is_written_as_it_was_shown() {
        let start = NaiveDate::from_ymd_opt(2026, 10, 20)
            .and_then(|day| day.and_hms_opt(14, 0, 0))
            .expect("an instant");
        let timed = NewEvent::new(
            "Dentist",
            When::timed(start, start + chrono::Duration::minutes(45)).expect("a span"),
            "Main St 4",
        )
        .expect("an event");
        let effect = EffectName::of_proposal("p0123456789abcdef0123456789abcdef");
        assert_eq!(
            insert_body(&timed, &effect),
            serde_json::json!({
                "transactionId": effect.as_str(),
                "subject": "Dentist",
                "isAllDay": false,
                "location": {"displayName": "Main St 4"},
                "start": {"dateTime": "2026-10-20T14:00:00", "timeZone": "UTC"},
                "end": {"dateTime": "2026-10-20T14:45:00", "timeZone": "UTC"},
            })
        );
        let day = NewEvent::new(
            "Holiday",
            When::all_day(start.date(), start.date().succ_opt().expect("a day")).expect("a span"),
            "",
        )
        .expect("an event");
        assert_eq!(
            insert_body(&day, &effect),
            serde_json::json!({
                "transactionId": effect.as_str(),
                "subject": "Holiday",
                "isAllDay": true,
                "start": {"dateTime": "2026-10-20T00:00:00", "timeZone": "UTC"},
                "end": {"dateTime": "2026-10-21T00:00:00", "timeZone": "UTC"},
            })
        );
    }
}
