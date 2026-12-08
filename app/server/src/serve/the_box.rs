//! The box's own routes, no chain's.

use axum::Json;
use axum::extract::Request;
use axum::http::StatusCode;
use axum::response::Response;
use suzatary_api::clienterror::{MAX_BODY_BYTES, Report, Sent};
use suzatary_api::{routes, wire};
use suzatary_base::refusal::Refusal;

use super::body::Body;
use super::call::Call;
use super::guard::{Mapped, Reader, Reporter};
use super::params::{Asked, Params};
use super::reply::refused;
use super::{Chained, State};

/// The day a path names, `YYYY-MM-DD`.
pub(crate) struct Day(chrono::NaiveDate);

impl Params for Day {
    fn parse(asked: &Asked, _: &Chained) -> Result<Self, Refusal> {
        let raw = asked.segment("date")?;
        suzatary_base::day::parse_day(raw)
            .map(Self)
            .map_err(|failed| Refusal::bad_request(format!("date {failed}")))
    }
}

impl Body for Report {
    const CAP: usize = MAX_BODY_BYTES;

    type Wire = Sent;

    fn parse(sent: Sent, _: &State) -> Result<Self, Refusal> {
        Report::of(&sent)
    }
}

/// `GET /api/briefings`: every day that has one.
pub(crate) fn briefings(
    call: &Call<Reader, (), ()>,
) -> Result<Json<wire::BriefingsPayload>, Refusal> {
    let caps = call.chain.caps;
    crate::routes::briefings(caps.secretary.briefings, caps.secretary.conversations).map(Json)
}

/// The day a briefing path names: an ISO date, or `today`, the owner's day now.
#[derive(Clone, Copy)]
pub(crate) enum BriefingOn {
    Day(chrono::NaiveDate),
    Today,
}

impl Params for BriefingOn {
    fn parse(asked: &Asked, chained: &Chained) -> Result<Self, Refusal> {
        if asked.segment("date")? == "today" {
            return Ok(Self::Today);
        }
        Day::parse(asked, chained).map(|Day(day)| Self::Day(day))
    }
}

/// `GET /api/briefings/<date>`: one day's, block by block; `today` is the owner's day now.
pub(crate) fn briefing(
    call: &Call<Reader, BriefingOn, ()>,
) -> Result<Json<wire::BriefingPayload>, Refusal> {
    let caps = call.chain.caps;
    let day = match call.params {
        BriefingOn::Day(day) => day,
        BriefingOn::Today => suzatary_base::zone::Moment {
            at: caps.secretary.clock.now(),
            zone: call.state.deployment.zone,
        }
        .today(),
    };
    crate::routes::briefing(
        caps.secretary.briefings,
        caps.secretary.render,
        caps.secretary.conversations,
        caps.answers,
        day,
    )
    .map(Json)
}

/// `GET /api/calendar/<date>`: a week of the owner's calendars from that day.
pub(crate) fn calendar(
    call: &Call<Reader, Day, ()>,
) -> Result<Json<wire::CalendarPayload>, Refusal> {
    let caps = call.chain.caps;
    crate::routes::calendar(
        caps.secretary.calendar,
        caps.secretary.render,
        call.params.0,
    )
    .map(Json)
}

/// `GET /api/presence`: a writer's open page quiets the phone.
pub(crate) fn presence(call: &Call<Mapped, (), ()>) -> StatusCode {
    call.state.presence.seen();
    StatusCode::NO_CONTENT
}

/// `GET /api/about`: the version and build this process is.
pub(crate) fn about(
    call: &Call<Reader, (), ()>,
) -> Result<Json<suzatary_cards::wire::cards::AboutPayload>, Refusal> {
    let now = call.chain.caps.secretary.clock.now();
    call.state
        .stamp
        .about(&call.state.projects, &call.state.chains_read().set(now))
        .map(Json)
}

/// `GET /api/portal`: how this box wakes the Android portal.
pub(crate) fn portal(call: &Call<Reader, (), ()>) -> Json<wire::PortalPayload> {
    Json(wire::PortalPayload::from(call.state.portal.as_ref()))
}

/// `GET /api/releases`: the releases the plan store's plan declares.
pub(crate) fn releases(
    call: &Call<Reader, (), ()>,
) -> Result<Json<wire::ReleasesPayload>, Refusal> {
    let project = call
        .state
        .project()?
        .ok_or_else(|| Refusal::conflict("no chain this deployment mounts holds a release plan"))?;
    let now = call.chain.caps.secretary.clock.now();
    routes::releases(
        &project.chain,
        &project.plan,
        &call.state.chains_read().set(now),
    )
    .map(Json)
}

/// `POST /api/client-errors`: a tab's uncaught failure, logged as one `warn` line.
pub(crate) fn client_errors(call: &Call<Reporter, (), Report>) -> StatusCode {
    tracing::warn!("{}", call.body.line(&call.guard.0));
    StatusCode::NO_CONTENT
}

/// A GET under `/api/act/` is 405, or the frontend's index would answer it.
pub(crate) async fn act_read(request: Request) -> Response {
    refused(&Refusal::method_not_allowed(format!(
        "{} is POST-only; a read is one of /api/chain, /api/fold, /api/todo/<id>",
        request.uri().path()
    )))
}
