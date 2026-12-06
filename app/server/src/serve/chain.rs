//! A chain's routes: its objects, its folds, one todo, and who is reading it.

use axum::Json;
use prodrome_data::event::{Actor, TodoId};
use suzatary_api::routes;
use suzatary_api::{query, wire};
use suzatary_base::capability::Datetime;
use suzatary_base::conversation_id::DEFAULT;
use suzatary_base::reference::TodoRef;
use suzatary_base::refusal::{Refusal, Status};
use suzatary_lines::secretary::act_lines;
use suzatary_lines::secretary::act_lines::ActLine;
use suzatary_signatures::signatures::Seat;
use suzatary_signatures::signatures::Tap;

use super::body::{Body, MAX_ACT_BYTES};
use super::call::Call;
use super::guard::{Poster, Reader};
use super::params::{Asked, Params};
use super::reply::Immutable;
use super::{Chained, State};
use suzatary_inbox::secretary::stamp;
use suzatary_lines::wire::lines;

pub(crate) struct Folding {
    at: Datetime,
    limit: Option<usize>,
}

pub(crate) struct TodoAt {
    id: String,
    at: Datetime,
}

pub(crate) struct Treeing {
    at: Datetime,
    by: wire::TreeBy,
}

pub(crate) struct Since(prodrome_store::store::frontier::Since);

pub(crate) struct Wanted(query::Hashes);

/// A replica's objects, each a canonical literal refused one by one later, and the frontier it
/// held before them.
pub(crate) struct Literals {
    pub(super) objects: Vec<String>,
    pub(super) since: prodrome_store::store::frontier::Since,
    /// What travels beside them, read by the store posted to ([`suzatary_store::admission::Beside`]).
    pub(super) keys: std::collections::BTreeMap<String, Vec<String>>,
}

impl Literals {
    pub(super) fn posted(&self) -> routes::Posted<'_> {
        routes::Posted {
            objects: &self.objects,
            since: &self.since,
        }
    }
}

fn moment(asked: &Asked, chain: &Chained) -> Result<Datetime, Refusal> {
    query::moment("t", asked.query("t"), chain.caps.secretary.clock.now())
}

impl Params for Folding {
    fn parse(asked: &Asked, chain: &Chained) -> Result<Self, Refusal> {
        Ok(Self {
            at: moment(asked, chain)?,
            limit: query::fold_limit(asked.query("limit"))?,
        })
    }
}

impl Params for TodoAt {
    fn parse(asked: &Asked, chain: &Chained) -> Result<Self, Refusal> {
        Ok(Self {
            id: asked.segment("id")?.to_owned(),
            at: moment(asked, chain)?,
        })
    }
}

impl Params for TodoRef {
    fn parse(asked: &Asked, chain: &Chained) -> Result<Self, Refusal> {
        let text = asked.segment("id")?;
        Ok(Self {
            chain: chain.policy.name.clone(),
            id: TodoId::new(text)
                .map_err(|_| Refusal::not_found(format!("{text:?} is not a todo id")))?,
        })
    }
}

impl Params for Treeing {
    fn parse(asked: &Asked, chain: &Chained) -> Result<Self, Refusal> {
        Ok(Self {
            at: moment(asked, chain)?,
            by: query::tree_by(asked.query("by"))?,
        })
    }
}

impl Params for Since {
    fn parse(asked: &Asked, _: &Chained) -> Result<Self, Refusal> {
        query::since(asked.query("since")).map(Self)
    }
}

impl Params for Wanted {
    fn parse(asked: &Asked, _: &Chained) -> Result<Self, Refusal> {
        query::Hashes::parse(asked.query("hashes")).map(Self)
    }
}

impl Body for Literals {
    const CAP: usize = suzatary_api::routes::MAX_POSTED_BYTES;

    type Wire = wire::PostedObjects;

    /// Answered in the page's table (`written.failed`): a shape this build does not read is
    /// another build's (409), posted again; over the cap is 413, and every other fault 422, refused
    /// for good so no fault of a post holds back the posts behind it; `take_objects` still answers
    /// 400 for keys posted beside its objects, which no page of this build posts.
    async fn read(body: axum::body::Body, state: &State) -> Result<Self, Refusal> {
        use super::body::NotAnObject;
        let object = super::body::object(body, Self::CAP)
            .await
            .map_err(|not| match not {
                NotAnObject::Over(_) => Refusal::too_large(not.said()),
                NotAnObject::NotJson | NotAnObject::Other(_) => Refusal::unprocessable(not.said()),
            })?;
        let wire = serde_json::from_value(object).map_err(|failed| {
                Refusal::other_build(format!(
                    "this box runs another build and does not read this post ({failed}): it goes again once the box and this page agree"
                ))
            })?;
        Self::parse(wire, state)
    }

    fn parse(posted: wire::PostedObjects, _: &State) -> Result<Self, Refusal> {
        Ok(Self {
            since: query::since(Some(&posted.since))
                .map_err(|refused| Refusal::unprocessable(refused.message()))?,
            objects: posted.objects,
            keys: posted.keys,
        })
    }
}

impl Body for wire::Authoring {
    const CAP: usize = MAX_ACT_BYTES;

    type Wire = Self;

    fn parse(asked: Self, _: &State) -> Result<Self, Refusal> {
        Ok(asked)
    }
}

/// `GET …/chain`: every object, with the policy it is read under.
pub(crate) fn chain(call: &Call<Reader, (), ()>) -> Result<Json<wire::ChainPayload>, Refusal> {
    routes::chain(call.chain.caps.secretary.chain, &call.chain.policy).map(Json)
}

/// `GET …/content?hashes=<hashes>`: the literals of those objects of the chain, kept for good
/// by whoever asked.
pub(crate) fn content(
    call: &Call<Reader, Wanted, ()>,
) -> Result<Immutable<Json<wire::ContentPayload>>, Refusal> {
    routes::content(call.chain.caps.secretary.chain, &call.params.0)
        .map(|answer| Immutable(Json(answer)))
}

/// `GET …/tip`: the heads a replica compares against.
pub(crate) fn tip(call: &Call<Reader, (), ()>) -> Result<Json<wire::TipPayload>, Refusal> {
    routes::tip(call.chain.caps.secretary.chain).map(Json)
}

/// `GET …/fold`: every todo as the folds see it at `?t=`.
pub(crate) fn fold(call: &Call<Reader, Folding, ()>) -> Result<Json<wire::FoldPayload>, Refusal> {
    let caps = call.chain.caps;
    routes::fold(
        caps.secretary.render,
        &call.chain.policy.name,
        &call.chain.policy.untrusted,
        &call.state.chains_read().set(call.params.at),
        call.params.limit,
    )
    .map(Json)
}

/// `GET …/todo/<id>`: one todo, its reading page included.
pub(crate) fn todo(call: &Call<Reader, TodoAt, ()>) -> Result<Json<wire::TodoPayload>, Refusal> {
    let caps = call.chain.caps;
    // A chain no session builds offers no button; a plan that does not read is the box's fault.
    let project = call.state.project()?;
    let builder = match call
        .state
        .deployment
        .builder(&call.chain.policy.name, project.as_ref().map(|p| &p.chain))
    {
        Ok(routine) => Some(routine),
        Err(refused) if refused.status() == Status::Conflict => None,
        Err(refused) => return Err(refused),
    };
    routes::todo(
        caps.secretary.render,
        &call.chain.policy,
        call.state.deployment.zone,
        &call.state.chains_read().set(call.params.at),
        &call.params.id,
        builder,
    )
    .map(Json)
}

/// `POST …/todo/<id>/build`: the owner asks for the todo to be built, and the box files the
/// coding-session card that serves it; only his tap on that card fires a session.
pub(crate) fn build(
    call: &Call<Tap, TodoRef, ()>,
) -> Result<Json<suzatary_topics::wire::topics::ConversationPayload>, Refusal> {
    let project = call.state.project()?;
    let plan_store = project.as_ref().map(|project| &project.chain);
    call.state
        .with_cards(|caps, cards| {
            crate::secretary::routes::build(caps, &call.guard, cards, &call.params, plan_store)
        })
        .map(Json)
}

/// `GET …/tree`: the open list as a tree.
pub(crate) fn tree(call: &Call<Reader, Treeing, ()>) -> Result<Json<wire::TreePayload>, Refusal> {
    routes::tree(
        &call.chain.policy,
        &call.state.chains_read().set(call.params.at),
        call.params.by,
    )
    .map(Json)
}

/// `GET …/me`: the login the gate named, and the actor it writes as, if any.
pub(crate) fn me(call: &Call<Reader, (), ()>) -> Json<wire::MePayload> {
    Json(routes::me(
        &call.state.deployment,
        &call.chain.policy,
        &call.admitted,
    ))
}

/// `GET …/objects?since=<frontier>`: what this replica does not hold.
pub(crate) fn objects(
    call: &Call<Reader, Since, ()>,
) -> Result<Json<lines::ObjectsPayload>, Refusal> {
    routes::objects_since(
        call.chain.caps.secretary.chain,
        &call.chain.policy,
        &call.params.0,
        call.state.books(),
        call.state.first.caps.secretary.clock.now(),
    )
    .map(Json)
}

/// `GET …/skeleton?since=<frontier>`: what this replica does not hold, without literals.
pub(crate) fn skeleton(
    call: &Call<Reader, Since, ()>,
) -> Result<Json<suzatary_signatures::chain_skeleton::ChainSkeleton>, Refusal> {
    routes::chain_skeleton(
        call.chain.caps.secretary.chain,
        &call.chain.policy,
        &call.params.0,
        call.state.books(),
        call.state.first.caps.secretary.clock.now(),
        routes::Cut::PIECE,
    )
    .map(Json)
}

/// `POST …/objects`: a replica handing its objects over, sealed as the gate's actor.
pub(crate) fn take_objects(
    call: &Call<Poster, (), Literals>,
) -> Result<Json<lines::ReceiptPayload>, Refusal> {
    <() as suzatary_store::admission::Beside>::parse(&call.body.keys)
        .map_err(Refusal::bad_request)?;
    let caps = call.chain.caps;
    // A note's line is stamped by the todos it names as they stood before the post.
    let before = call.state.chains_read();
    let poster = call
        .chain
        .policy
        .named(&call.guard.0)
        .map_err(|unnamed| Refusal::forbidden(unnamed.to_string()))?;
    let (receipt, heard) = routes::receive_objects(
        caps.secretary.chain,
        caps.secretary.render,
        &call.chain.policy,
        &call.body.posted(),
        &call.state.frontiers,
        &poster,
    )?;
    if !heard.is_empty() {
        noted(
            &call.state,
            &before,
            &heard,
            call.state.first.caps.secretary.clock.now(),
            Seat::of(&call.admitted),
        );
    }
    Ok(Json(receipt))
}

/// `POST …/author`: the authoring without the append; the write's decision, so the write's guard.
pub(crate) fn author(
    call: &Call<Actor, (), wire::Authoring>,
) -> Result<Json<wire::AuthoredPayload>, Refusal> {
    let named = call
        .chain
        .policy
        .named(&call.guard)
        .map_err(|unnamed| Refusal::forbidden(unnamed.to_string()))?;
    let secretary = &call.chain.caps.secretary;
    routes::author(
        secretary.chain,
        secretary.clock,
        secretary.render,
        &call.state.deployment,
        &call.chain.policy,
        &call.body,
        &named,
    )
    .map(Json)
}

/// Append acts to the default conversation, each stamped by what `read` holds of the todo it
/// names; a failure to note is not the write's failure, so it is a log line, not the answer's.
fn noted(
    state: &State,
    read: &suzatary_signatures::chain_set::Read,
    lines: &[ActLine],
    now: Datetime,
    from: Seat,
) {
    let first = state.first.caps;
    let noting = suzatary_lines::secretary::conversations::read_or_open_default(
        first.secretary.conversations,
        first.secretary.model,
        &DEFAULT,
        now,
    )
    .and_then(|_| {
        let set = read.set(now);
        lines.iter().try_for_each(|line| {
            let by = stamp::pointing(
                stamp::Speaker::at(&line.actor, from),
                std::slice::from_ref(&line.reference),
                &set,
            );
            act_lines::note_act(first.secretary.conversations, &DEFAULT, line, by)
        })
    });
    if let Err(failed) = noting {
        tracing::warn!("act: written, and not noted in the conversation: {failed}");
    }
    state.heard(&DEFAULT);
}
