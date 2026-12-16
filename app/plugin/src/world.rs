//! The world a run is replayed in: what the network answers, which secrets resolve, the instant
//! and, for a mailbox, its folders. A tape holds one world for its trial and one for each step,
//! the step's own being the tape's with the changes of every step up to it.

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::Duration;

use suzatary_base::capability::Secret;
use suzatary_io_access::http::{Http, HttpError, Req, Resp};
use suzatary_io_access::secrets::{Resolves, SecretError};

use crate::{Account, Effects, Keeps, Rotated, Wall};

/// What the network does with one URL: it answers, or the answer is lost on the way, as the host
/// refuses one that passes its cap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Answer {
    Answered { status: u16, body: String },
    Lost,
}

/// What one run can reach. It never changes: a step's world is a new one made from the one
/// before it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct World {
    pub(crate) at: Duration,
    pub(crate) credentials: Arc<BTreeMap<String, String>>,
    pub(crate) answers: BTreeMap<String, Answer>,
    pub(crate) mailbox: Option<Arc<Account>>,
}

impl World {
    /// The account of a tape for a mailbox.
    #[must_use]
    pub fn mailbox(&self) -> Option<&Arc<Account>> {
        self.mailbox.as_ref()
    }

    /// What a run in this world reaches: the world for the network and the secret store, and a
    /// wall clock stopped at its instant.
    #[must_use]
    pub fn effects(self: &Arc<Self>) -> Effects {
        Effects {
            http: Arc::clone(self) as Arc<dyn Http>,
            secrets: Arc::clone(self) as Arc<_>,
            wall: Wall::At(self.at),
        }
    }
}

impl Http for World {
    fn send(&self, req: Req) -> Result<Resp, HttpError> {
        match self.answers.get(&req.url) {
            None => Err(HttpError::NotSent(
                "the request is not on the tape".to_owned(),
            )),
            Some(Answer::Lost) => Err(HttpError::Lost("the answer is lost on the tape".to_owned())),
            Some(Answer::Answered { status, body }) => Ok(Resp {
                status: *status,
                headers: Vec::new(),
                body: body.clone().into_bytes(),
            }),
        }
    }
}

impl Resolves for World {
    fn get(&self, name: &str, _reason: &str) -> Result<Option<Secret>, SecretError> {
        Ok(self.credentials.get(name).map(Secret::new))
    }
}

/// A replay keeps nothing: every replay of a tape reads the credentials it was recorded with.
impl Keeps for World {
    fn keep(&self, _rotated: Rotated) -> Result<(), SecretError> {
        Ok(())
    }
}
