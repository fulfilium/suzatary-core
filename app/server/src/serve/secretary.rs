//! The secretary's routes.

use crate::secretary::routes as secretary_routes;
use axum::Json;
use axum::http::header;
use axum::response::{IntoResponse, Response};
use prodrome_data::event::Hash;
use suzatary_api::wire::BlockRender;
use suzatary_api::wire::RecordPayload;
use suzatary_api::wire::Uploaded;
use suzatary_base::conversation_id::ConversationId;
use suzatary_base::refusal::{Refusal, shown};
use suzatary_held::attachment::{Attachment, AttachmentId};
use suzatary_held::file_read::Withheld;
use suzatary_io_local::attachments::{Stored, UploadError};
use suzatary_topics::secretary::readings;
use suzatary_topics::wire::topics as wire;

use super::body::Bytes;
use super::call::Call;
use super::guard::{Reader, Writer};
use super::params::{Asked, Params};
use super::{Chained, State};
use suzatary_memory::secretary::copied::Copied;
use suzatary_memory::secretary::memory::FactId;

/// The proposals to draw, by conversation.
pub(crate) struct Drawn(Vec<(ConversationId, Vec<usize>)>);

pub(crate) struct Block {
    id: ConversationId,
    sha: String,
}

/// `PUT /api/uploads/<sha256>`: the name the bytes are kept under, and where.
pub(crate) struct Put {
    id: AttachmentId,
    keep: Keep,
}

enum Keep {
    /// Held back if it names an identity number.
    OnTheBox,
    /// In the owner's Drive, under the name the file was picked with (blank for none).
    Private { name: String },
}

/// Upload bytes, served so they never read as a page.
pub(crate) struct Served(Attachment, Vec<u8>);

/// The `conversation` segment.
pub(crate) fn conversation_named(asked: &Asked) -> Result<ConversationId, Refusal> {
    ConversationId::new(asked.segment("conversation")?)
        .map_err(|failed| Refusal::bad_request(failed.to_string()))
}

impl Params for ConversationId {
    fn parse(asked: &Asked, _: &Chained) -> Result<Self, Refusal> {
        conversation_named(asked)
    }
}

impl Params for Drawn {
    fn parse(asked: &Asked, _: &Chained) -> Result<Self, Refusal> {
        let named =
            || Refusal::bad_request("name the proposals to draw: ?of=<conversation>:<n>.<n>,…");
        let one = |text: &str| {
            let (id, indices) = text.split_once(':').ok_or_else(named)?;
            let id = ConversationId::new(id)
                .map_err(|failed| Refusal::bad_request(failed.to_string()))?;
            let indices = indices
                .split('.')
                .map(|n| {
                    n.parse()
                        .map_err(|_| Refusal::bad_request(format!("proposal {n} is not an index")))
                })
                .collect::<Result<Vec<usize>, _>>()?;
            Ok((id, indices))
        };
        let of = asked.query("of").ok_or_else(named)?;
        of.split(',')
            .map(one)
            .collect::<Result<_, Refusal>>()
            .map(Self)
    }
}

impl Params for Block {
    fn parse(asked: &Asked, _: &Chained) -> Result<Self, Refusal> {
        Ok(Self {
            id: conversation_named(asked)?,
            sha: asked.segment("sha")?.to_owned(),
        })
    }
}

impl Params for FactId {
    fn parse(asked: &Asked, _: &Chained) -> Result<Self, Refusal> {
        let id = asked.segment("id")?;
        id.parse().map_err(|_| {
            Refusal::bad_request(format!("a fact is named by its number, not {}", shown(id)))
        })
    }
}

impl Params for Hash {
    fn parse(asked: &Asked, _: &Chained) -> Result<Self, Refusal> {
        let node = asked.segment("node")?;
        Hash::new(node).map_err(|_| {
            Refusal::bad_request(format!(
                "a summary is named by its node's 64-hex name, not {}",
                shown(node)
            ))
        })
    }
}

impl Params for AttachmentId {
    fn parse(asked: &Asked, _: &Chained) -> Result<Self, Refusal> {
        asked.segment("id")?.parse().map_err(
            |failed: suzatary_held::attachment::AttachmentError| {
                Refusal::bad_request(failed.to_string())
            },
        )
    }
}

impl Params for Put {
    fn parse(asked: &Asked, chain: &Chained) -> Result<Self, Refusal> {
        Ok(Self {
            id: AttachmentId::parse(asked, chain)?,
            keep: match asked.query("private") {
                None => Keep::OnTheBox,
                Some(name) => Keep::Private {
                    name: name.to_owned(),
                },
            },
        })
    }

    /// A file is named by its hash in the path and may be named in the query: a pushed record
    /// holds neither.
    fn recorded(target: &str) -> String {
        let path = target.split('?').next().unwrap_or_default();
        path.rsplit_once('/')
            .map_or(path, |(directory, _)| directory)
            .to_owned()
    }
}

impl IntoResponse for Served {
    fn into_response(self) -> Response {
        let Served(attachment, bytes) = self;
        (
            [
                (
                    header::CONTENT_TYPE,
                    header::HeaderValue::from_static(attachment.media_type.as_str()),
                ),
                (
                    header::X_CONTENT_TYPE_OPTIONS,
                    header::HeaderValue::from_static("nosniff"),
                ),
                (
                    header::CONTENT_SECURITY_POLICY,
                    header::HeaderValue::from_static("default-src 'none'; sandbox"),
                ),
            ],
            bytes,
        )
            .into_response()
    }
}

fn uploads(state: &State) -> Result<&super::Uploads, Refusal> {
    state
        .uploads
        .as_deref()
        .ok_or_else(|| Refusal::not_found("this server keeps no uploads"))
}

/// `GET …/memory`.
pub(crate) fn memory(call: &Call<Reader, (), ()>) -> Result<Json<wire::MemoryPayload>, Refusal> {
    secretary_routes::memory(call.chain.caps.secretary.memories).map(Json)
}

/// `GET …/record`.
pub(crate) fn record(call: &Call<Reader, (), ()>) -> Result<Json<RecordPayload>, Refusal> {
    secretary_routes::record(&call.chain.caps.secretary.memories.digests).map(Json)
}

/// `GET /api/secretary/drawn?of=…`: the proposals named, drawn in one read.
pub(crate) fn drawn(
    call: &Call<Reader, Drawn, ()>,
) -> Result<Json<suzatary_api::wire::DrawnList>, Refusal> {
    let Drawn(asked) = &call.params;
    call.state
        .with_cards(|caps, cards| {
            let read = call.state.chains_read();
            secretary_routes::drawn(caps, cards, &read.set(caps.secretary.clock.now()), asked)
        })
        .map(Json)
}

/// `GET …/blocks/<sha>`: the box renders only blocks a model wrote.
pub(crate) fn block(call: &Call<Reader, Block, ()>) -> Result<Json<BlockRender>, Refusal> {
    let Block { id, sha } = &call.params;
    // A block a stream closed is no slot's words yet, so its render is kept nowhere.
    let found = match call.state.workers.closed(id, sha) {
        Some(source) => Some((source, Copied::NoSlot)),
        None => readings::block_named(
            &*suzatary_lines::secretary::transcript::read(
                call.chain.caps.secretary.conversations,
                id,
            )?,
            sha,
        ),
    };
    let Some((source, copied)) = found else {
        return Err(Refusal::not_found(format!(
            "no answer in {id} holds a block {}",
            shown(sha)
        )));
    };
    let block = suzatary_held::held_value::drawable(&source);
    let key = suzatary_todo::rendering::ANSWER
        .key(&block)
        .map_err(|e| Refusal::internal(e.to_string()))?;
    call.chain
        .caps
        .answers
        .block(&block, &copied)
        .map(|html| {
            Json(BlockRender {
                html: html.as_str().to_owned(),
                key,
                copied: (&copied).into(),
            })
        })
        .map_err(|refused| Refusal::unprocessable(refused.to_string()))
}

/// `PUT /api/uploads/<sha256>`: the bytes kept once under the name they hash to. A PDF is read and
/// a private file goes to Drive before the lines are held.
pub(crate) fn put(call: &Call<Writer, Put, Bytes>) -> Result<Json<Uploaded>, Refusal> {
    let uploads = uploads(&call.state)?;
    let Put { id, keep } = &call.params;
    let Bytes(bytes) = &call.body;
    if AttachmentId::of(bytes) != *id {
        return Err(Refusal::bad_request(format!(
            "these bytes are not {id}, the name in the path"
        )));
    }
    let accepted = match keep {
        Keep::Private { name } => uploads
            .store
            .accept_private(bytes, name, uploads.vault.as_ref()),
        Keep::OnTheBox => uploads.store.accept(bytes),
    };
    let kept = accepted.and_then(|accepted| {
        let lines = call.chain.caps.secretary.conversations.lines.locked()?;
        Ok(uploads.store.keep(accepted, &*lines)?)
    });
    match kept {
        Ok(file) => Ok(Json(Uploaded::Kept {
            file: wire::AttachmentRow::from(&file),
            attachment: file,
        })),
        // Held back; the owner may keep it in the owner's Drive.
        Err(UploadError::Withheld(why @ (Withheld::HeldNumber | Withheld::Form))) => {
            Ok(Json(Uploaded::Sensitive {
                why: why.to_string(),
                folder: suzatary_held::vault::FOLDER.to_owned(),
            }))
        }
        Err(
            failed @ (UploadError::Refused(_)
            | UploadError::Withheld(_)
            | UploadError::Unread(_)
            | UploadError::Drive(_)),
        ) => Err(Refusal::bad_request(failed.to_string())),
        Err(failed @ UploadError::Store(_)) => Err(Refusal::internal(failed.to_string())),
    }
}

/// `GET …/attachments/<id>`.
pub(crate) fn photo(call: &Call<Reader, AttachmentId, ()>) -> Result<Served, Refusal> {
    match uploads(&call.state)?
        .store
        .attachment(&call.params)?
        .ok_or_else(|| Refusal::not_found(format!("no upload {} in the store", call.params)))?
    {
        Stored::Here { attachment, bytes } => Ok(Served(attachment, bytes)),
        Stored::Private { copy, .. } => Err(Refusal::not_found(format!(
            "a private file is kept in your Drive at {}, not here",
            copy.path
        ))),
    }
}
