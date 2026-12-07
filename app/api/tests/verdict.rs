//! What a door said of one line, and the one check of it. A law states its cases as rows of
//! `(step, line, Want)`; a failure names the step and shows what was wanted beside what the door
//! said and every answer it gave.

use prodrome_data::event::Hash;
use suzatary_api::sync::Received;
use suzatary_signatures::wire::signatures::RefusalKind;

/// The door's answer to one line of a post.
#[derive(Debug, PartialEq)]
pub enum Said {
    Taken,
    Refused(RefusalKind, String),
}

impl Said {
    /// What `received` says of the line named `name`; a line it neither took nor refused is a
    /// finding of the test, not an answer.
    pub fn of(received: &Received, name: &Hash) -> Self {
        if received
            .outcome
            .taken
            .iter()
            .any(|(taken, _)| taken == name)
        {
            return Self::Taken;
        }
        let refused = received
            .outcome
            .refused
            .iter()
            .find(|refused| refused.name.as_ref() == Some(name))
            .expect("taken or refused");
        Self::Refused(refused.reason.kind(), refused.reason.said())
    }

    /// Whether the door will never change its answer to this line: taken, or refused for good or
    /// as outdated; what is refused for now or for trust goes again with a later post.
    pub fn is_settled(&self) -> bool {
        match self {
            Self::Taken | Self::Refused(RefusalKind::Final | RefusalKind::Outdated, _) => true,
            Self::Refused(RefusalKind::Trust | RefusalKind::Later, _) => false,
        }
    }

    pub fn is_taken(&self) -> bool {
        *self == Self::Taken
    }

    fn meets(&self, want: Want) -> bool {
        match want {
            Want::Taken => self.is_taken(),
            Want::Final(part) => {
                matches!(self, Self::Refused(RefusalKind::Final, why) if why.contains(part))
            }
            Want::Later(part) => {
                matches!(self, Self::Refused(RefusalKind::Later, why) if why.contains(part))
            }
            Want::Outdated => matches!(self, Self::Refused(RefusalKind::Outdated, _)),
            Want::Refused => !self.is_taken(),
        }
    }
}

/// What a case wants of the door: the line taken, or refused on those grounds, the words naming
/// a part of the reason it gives.
#[derive(Debug, Clone, Copy)]
pub enum Want<'a> {
    Taken,
    /// Refused for good.
    Final(&'a str),
    /// Refused for now: the line is posted again later.
    Later(&'a str),
    /// Refused as sealed under rules older than the box's.
    Outdated,
    /// Refused, on any grounds.
    Refused,
}

/// The check of one case: the door's answer to `name` in `received` meets `want`.
pub fn expect(step: &str, received: &Received, name: &Hash, want: Want) {
    let said = Said::of(received, name);
    assert!(
        said.meets(want),
        "{step}: wanted {want:?}, the door said {said:?}\n{:?}",
        received.outcome
    );
}
