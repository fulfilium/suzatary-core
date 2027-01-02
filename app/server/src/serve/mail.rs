//! The mail's routes, read-only: the inbox, a search, one message and one thread.

use axum::Json;
use suzatary_api::{query, routes, wire};
use suzatary_base::refusal::Refusal;
use suzatary_mail::mail::Cursor;
use suzatary_mail::mail::mailbox::Named;

use suzatary_triage::mail::watch;

use super::Chained;
use super::call::Call;
use super::guard::Reader;
use super::params::{Asked, Params};

pub(crate) struct Page {
    account: Option<String>,
    limit: usize,
    before: Option<Cursor>,
}

pub(crate) struct Search {
    q: String,
    page: Page,
}

pub(crate) struct Subjects(Vec<Named>);

pub(crate) struct Message(String);

pub(crate) struct Thread {
    id: String,
    limit: usize,
}

impl Params for Page {
    fn parse(asked: &Asked, _: &Chained) -> Result<Self, Refusal> {
        Ok(Self {
            account: asked.query("account").map(str::to_owned),
            limit: query::limit(asked.query("limit"))?,
            before: query::before(asked.query("before"))?,
        })
    }
}

impl Params for Search {
    fn parse(asked: &Asked, chain: &Chained) -> Result<Self, Refusal> {
        Ok(Self {
            q: query::search_query(asked.query("q"))?,
            page: Page::parse(asked, chain)?,
        })
    }
}

impl Params for Subjects {
    fn parse(asked: &Asked, _: &Chained) -> Result<Self, Refusal> {
        query::named(asked.query("of")).map(Self)
    }
}

impl Params for Message {
    fn parse(asked: &Asked, _: &Chained) -> Result<Self, Refusal> {
        Ok(Self(asked.segment("id")?.to_owned()))
    }
}

impl Params for Thread {
    fn parse(asked: &Asked, _: &Chained) -> Result<Self, Refusal> {
        Ok(Self {
            id: asked.segment("id")?.to_owned(),
            limit: query::limit(asked.query("limit"))?,
        })
    }
}

/// `GET /api/mail/inbox`: the newest mail, by date.
pub(crate) fn inbox(call: &Call<Reader, Page, ()>) -> Result<Json<wire::InboxPayload>, Refusal> {
    let Page {
        account,
        limit,
        before,
    } = &call.params;
    routes::inbox(
        call.chain.caps.secretary.mail,
        account.as_deref(),
        *limit,
        before.clone(),
    )
    .map(Json)
}

/// `GET /api/mail/search?q=`: a notmuch query, verbatim.
pub(crate) fn search(
    call: &Call<Reader, Search, ()>,
) -> Result<Json<wire::MailSearchPayload>, Refusal> {
    let Search { q, page } = &call.params;
    routes::search(
        call.chain.caps.secretary.mail,
        q,
        page.account.as_deref(),
        page.limit,
        page.before.clone(),
    )
    .map(Json)
}

/// `GET /api/mail/message/<id>`: one message, with the todos it sourced.
pub(crate) fn message(call: &Call<Reader, Message, ()>) -> Result<Json<wire::MailPage>, Refusal> {
    let caps = call.chain.caps;
    routes::message(
        caps.secretary.mail,
        caps.secretary.render,
        &call.chain.policy,
        &call.state.chains_read().set(caps.secretary.clock.now()),
        &call.params.0,
    )
    .map(Json)
}

/// `GET /api/mail/subjects?of=<name>,…`: the subject of each mail and thread a page links.
pub(crate) fn subjects(
    call: &Call<Reader, Subjects, ()>,
) -> Result<Json<wire::SubjectsPayload>, Refusal> {
    routes::subjects(call.chain.caps.secretary.mail, &call.params.0).map(Json)
}

/// `GET /api/mail/thread/<id>`: one thread, newest `?limit=` messages.
pub(crate) fn thread(
    call: &Call<Reader, Thread, ()>,
) -> Result<Json<wire::ThreadPayload>, Refusal> {
    let caps = call.chain.caps;
    routes::thread(
        caps.secretary.mail,
        caps.secretary.render,
        &call.chain.policy,
        &call.state.chains_read().set(caps.secretary.clock.now()),
        &call.params.id,
        call.params.limit,
    )
    .map(Json)
}

/// `GET /api/mail/watches`: every watch on expected mail that waits.
pub(crate) fn watches(
    call: &Call<Reader, (), ()>,
) -> Result<Json<suzatary_triage::wire::triage::WatchesPayload>, Refusal> {
    let caps = call.chain.caps;
    let now = prodrome_data::instant::instant_of(caps.secretary.clock.now());
    Ok(Json(watch::listed(caps.secretary.watches, now)?))
}
