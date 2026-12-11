//! The tap: the one door out of a conversation into the world; the function that sends takes a
//! `&Tap`, minted only for a tap the store holds.

use prodrome_data::event::Actor;

use super::Seat;

/// A witness that the owner asked in person, from a device the owner trusts, not a permission for any
/// particular act.
///
/// It is deliberately not `Clone`, `Copy` or `Default`, so it cannot outlive its perform, and
/// its field is private, so nothing builds one but [`Tap::of_stored`]:
///
/// ```compile_fail
/// let tap = suzatary_signatures::signatures::Tap {
///     who: prodrome_data::event::Actor::new("ada").unwrap(),
///     seat: suzatary_signatures::signatures::Seat::Device,
/// };
/// ```
#[derive(Debug)]
pub struct Tap {
    who: Actor,
    seat: Seat,
}

impl Tap {
    /// The witness for a tap the store holds, which the executor performs: the store's door took
    /// it under a key the history trusts for `who` and refused the root key's perform of a card that
    /// sends, and the route that wrote one itself had asked the same of its request. It names the
    /// device seat, because those checks have already judged the seat.
    #[must_use]
    pub fn of_stored(who: Actor) -> Self {
        Self {
            who,
            seat: Seat::Device,
        }
    }

    #[must_use]
    pub fn seat(&self) -> Seat {
        self.seat
    }

    /// The deployment's mapping of the peer, never a request field.
    #[must_use]
    pub fn who(&self) -> &Actor {
        &self.who
    }
}
