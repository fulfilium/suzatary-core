//! `GET /api/held/reveal`: one held value (`suzatary_held::held_value`), a number or a file, for
//! the owner's tap, asked under a trusted device's signature.
//!
//! The answer carries the value or the file once. The box keeps only `{"type":"NotKept"}` for a
//! replay of the request, and nothing logs, stores, tags or pushes the value.

use axum::Json;
use suzatary_api::wire::RevealPayload;
use suzatary_base::conversation_id::ConversationId;
use suzatary_base::refusal::Refusal;
use suzatary_held::held_value::{Handle, Holder, Holders, Place};
use suzatary_secretary::secretary::opening::Opening;
use suzatary_secretary::secretary::read_holders::ReadHolders;

use super::Chained;
use super::call::Call;
use super::guard::Signed;
use super::params::{Asked, Params};
use super::reply::Untagged;

/// What a reveal names.
pub(crate) enum Revealing {
    /// A number in the owner's own mail, which a mail page shows.
    InMail(Place),
    /// A file, or a number in one, revealed only in a conversation that holds the file: a
    /// handle carries a file's source, so a model could write one naming any file.
    Read {
        handle: Handle,
        /// The conversation the placeholder is drawn in.
        conversation: ConversationId,
    },
}

impl Params for Revealing {
    fn parse(asked: &Asked, _: &Chained) -> Result<Self, Refusal> {
        let handle = asked
            .query("handle")
            .ok_or_else(|| Refusal::bad_request("a reveal names its handle"))?;
        let handle =
            Handle::parse(handle).map_err(|refused| Refusal::bad_request(refused.to_string()))?;
        match (handle, asked.query("conversation")) {
            (Handle::Value(place), _) if matches!(place.holder(), Holder::Message(_)) => {
                Ok(Self::InMail(place))
            }
            (handle, Some(conversation)) => Ok(Self::Read {
                handle,
                conversation: ConversationId::new(conversation)
                    .map_err(|refused| Refusal::bad_request(refused.to_string()))?,
            }),
            (_, None) => Err(Refusal::bad_request(
                "a file's handle is revealed only in the conversation that holds the file; name it",
            )),
        }
    }

    /// A handle names a mail or a file, so a pushed record keeps the path alone.
    fn recorded(target: &str) -> String {
        target.split('?').next().unwrap_or_default().to_owned()
    }
}

/// The value or file a handle names, read again from what holds it.
pub(crate) fn reveal(
    call: &Call<Signed, Revealing, ()>,
) -> Result<Untagged<Json<RevealPayload>>, Refusal> {
    revealed(call).map(|payload| Untagged(Json(payload)))
}

fn revealed(call: &Call<Signed, Revealing, ()>) -> Result<RevealPayload, Refusal> {
    let caps = &call.state.first.caps.secretary;
    let (handle, read) = match &call.params {
        Revealing::InMail(place) => (Handle::Value(place.clone()), ReadHolders::default()),
        Revealing::Read {
            handle,
            conversation,
        } => {
            let read = ReadHolders::of(&suzatary_lines::secretary::conversations::read(
                caps.conversations,
                conversation,
            )?);
            if !read.holds(handle) {
                return Err(Refusal::forbidden(
                    "that conversation does not hold the file this handle names, so it is not shown",
                ));
            }
            (handle.clone(), read)
        }
    };
    let opening = Opening { caps, read: &read };
    let holders = Holders {
        mail: call.state.reveal.as_ref(),
        files: &opening,
    };
    holders
        .read(&handle)
        .map_err(|failed| Refusal::internal(failed.to_string()))
        .and_then(RevealPayload::of)
}
