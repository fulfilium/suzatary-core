//! The consents the box holds open, each begun by a tapped card and bound to the actor who tapped
//! it; in memory alone, so no verifier is ever written down.

use std::collections::BTreeMap;
use suzatary_base::capability::Datetime;
use suzatary_lines::secretary::{conversations, transcript};

use chrono::NaiveDateTime;
use prodrome_data::event::Actor;

use suzatary_grant::State;
use suzatary_inbox::secretary::inbox::ProposalId;
use suzatary_inbox::secretary::responded::{Done, Performed, Tried};
use suzatary_mail::mail::address::EmailAddress;

/// How long a consent stays open from the tap that began it, the moment the card's "open until"
/// names, so a slow answer and Google's warning pages do not cut it short; the state is held in
/// memory and taken once by the actor who tapped, and the bound closes a consent link left in a
/// browser's history.
#[must_use]
pub fn lasts() -> chrono::Duration {
    chrono::Duration::minutes(LASTS_MINUTES)
}

const LASTS_MINUTES: i64 = 30;

/// The client a consent was opened from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Via {
    Browser,
    /// The portal app's web view, which adds [`APP_AGENT`] to its user agent.
    App,
}

/// The word the portal app adds to its web view's user agent (`MainActivity.java`).
pub const APP_AGENT: &str = "SuzataryPortal";

impl Via {
    /// A request's client. A browser can send any agent, so this decides only where the owner
    /// who tapped the card lands; the actor and the state still gate the callback.
    #[must_use]
    pub fn of_agent(agent: Option<&str>) -> Self {
        match agent {
            Some(agent) if agent.split_whitespace().any(|word| word == APP_AGENT) => Via::App,
            Some(_) | None => Via::Browser,
        }
    }

    /// What a log line calls this client.
    #[must_use]
    pub fn kind(self) -> &'static str {
        match self {
            Via::Browser => "browser",
            Via::App => "app",
        }
    }
}

/// How a callback ended its card, as the app's link says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Done,
    Refused,
    NotOpen,
}

impl Outcome {
    #[must_use]
    pub fn of<S>(taken: &Taken<S>, performed: &Performed) -> Self {
        match (taken, performed) {
            (Taken::Lapsed(_), _) => Outcome::NotOpen,
            (_, Performed::Done(_)) => Outcome::Done,
            (_, Performed::Tried(_) | Performed::Unknown { .. }) => Outcome::Refused,
        }
    }

    fn word(self) -> &'static str {
        match self {
            Outcome::Done => "done",
            Outcome::Refused => "refused",
            Outcome::NotOpen => "not-open",
        }
    }
}

/// The link only the app handles (`AndroidManifest.xml`): the card and the outcome, and nothing
/// a consent holds.
#[must_use]
pub fn app_link(card: &ProposalId, outcome: Outcome) -> String {
    format!("suzatary://google/{}/{}", card.as_str(), outcome.word())
}

/// A consent the box holds open, and the `S` that a callback finishes it with.
#[derive(Clone, PartialEq, Eq)]
pub struct Begun<S> {
    pub card: ProposalId,
    /// Only a callback from this actor is read.
    pub by: Actor,
    /// When it lapses, UTC.
    pub until: NaiveDateTime,
    /// Where it was last opened from.
    pub via: Via,
    /// The provider's consent page, which carries the state in the clear.
    pub link: String,
    pub sign_in: S,
}

// The link carries the state, and the sign-in the verifier, so neither is printed.
impl<S> std::fmt::Debug for Begun<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Begun")
            .field("card", &self.card)
            .field("by", &self.by)
            .field("until", &self.until)
            .field("via", &self.via)
            .finish_non_exhaustive()
    }
}

/// What a callback's state found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Taken<S> {
    /// Never drawn here, already used, or closed by a restart.
    Unknown,
    /// A consent past its time.
    Lapsed(Begun<S>),
    /// A consent another actor began.
    NotYours(Begun<S>),
    /// The consent the callback finishes.
    Yours(Box<Begun<S>>),
}

/// Why a card's consent does not open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shut {
    /// The card holds none, or one past its time.
    NotOpen,
    /// Another actor began it.
    NotYours,
}

/// The consents that the box holds open, by their state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Open<S>(BTreeMap<State, Begun<S>>);

impl<S> Default for Open<S> {
    fn default() -> Self {
        Self(BTreeMap::new())
    }
}

impl<S> Taken<S> {
    /// The consent the callback found, whoever it belonged to.
    #[must_use]
    pub fn begun(&self) -> Option<&Begun<S>> {
        match self {
            Taken::Unknown => None,
            Taken::Lapsed(begun) | Taken::NotYours(begun) => Some(begun),
            Taken::Yours(begun) => Some(begun),
        }
    }
}

impl<S> Open<S> {
    /// Closes any consent the same card held, so the earlier link opens nothing.
    pub fn open(&mut self, state: State, begun: Begun<S>) {
        self.0.retain(|_, held| held.card != begun.card);
        self.0.insert(state, begun);
    }

    /// Marks the consent `by` began on `card` as opened from `via`, and returns it.
    ///
    /// # Errors
    /// [`Shut`], and the consent stays as it was.
    pub fn opened(
        &mut self,
        card: &ProposalId,
        by: &Actor,
        via: Via,
        now: NaiveDateTime,
    ) -> Result<&Begun<S>, Shut> {
        let begun = self
            .0
            .values_mut()
            .find(|begun| begun.card == *card && now < begun.until)
            .ok_or(Shut::NotOpen)?;
        if begun.by != *by {
            return Err(Shut::NotYours);
        }
        begun.via = via;
        Ok(begun)
    }

    /// The state is closed whatever it finds, so a replayed code finds nothing.
    pub fn take(&mut self, state: &State, by: &Actor, now: NaiveDateTime) -> Taken<S> {
        match self.0.remove(state) {
            None => Taken::Unknown,
            Some(begun) if begun.by != *by => Taken::NotYours(begun),
            Some(begun) if now >= begun.until => Taken::Lapsed(begun),
            Some(begun) => Taken::Yours(Box::new(begun)),
        }
    }

    /// Closes every lapsed consent.
    pub fn lapse(&mut self, now: NaiveDateTime) {
        self.0.retain(|_, begun| now < begun.until);
    }
}

/// In no capability record, so only a tap begins a consent and only the callback finishes one.
pub trait Consents: Sync {
    /// Running until it lapses, or why it could not begin: the authorization-code grant named
    /// `grant`, found in the table that declares it.
    fn begin_grant(
        &self,
        card: &ProposalId,
        grant: &str,
        account: &EmailAddress,
        by: &Actor,
        now: Datetime,
    ) -> Performed;
}

/// How a callback that finished no consent names who sent it, and what the owner taps to try
/// again.
#[derive(Debug, Clone, Copy)]
pub struct Provider<'a> {
    /// The provider as a sentence starts with it.
    pub name: &'a str,
    pub again: &'a str,
}

/// How a callback that finished no consent ends the card it found.
#[must_use]
pub fn refused<S>(
    taken: &Taken<S>,
    error: Option<&str>,
    provider: Provider<'_>,
) -> Option<(ProposalId, Performed)> {
    let Provider { name, again } = provider;
    let ended = |begun: &Begun<S>, why: String| {
        Some((
            begun.card.clone(),
            Performed::Tried(Tried::NotSent {
                reason: format!("{why}; {again}"),
            }),
        ))
    };
    match (taken, error) {
        (Taken::Unknown, _) | (Taken::Yours(_), None) => None,
        (Taken::Lapsed(begun), _) => ended(
            begun,
            format!("{name} sent you back after the sign-in's {LASTS_MINUTES} minutes had passed"),
        ),
        (Taken::NotYours(begun), _) => ended(
            begun,
            format!(
                "{name} sent back a browser signed in to the tailnet as someone other than who \
                 tapped the card, so nothing was kept"
            ),
        ),
        (Taken::Yours(begun), Some(error)) => ended(
            begun,
            format!("{name} did not grant it ({error}), so nothing was kept"),
        ),
    }
}

/// Ends `card` as the box and says so in its conversation, which it returns.
pub fn end(
    conversations: suzatary_lines::secretary::conversations::Conversations<'_>,
    inbox: &dyn suzatary_store::store::Prodrome<suzatary_inbox::secretary::inbox_event::InboxEvent>,
    card: &ProposalId,
    at: Datetime,
    performed: Performed,
) -> Result<Option<suzatary_base::conversation_id::ConversationId>, suzatary_base::refusal::Refusal>
{
    let said = match &performed {
        Performed::Done(Done::Acted { what }) => format!("Signed in: {what}."),
        Performed::Tried(Tried::NotSent { reason } | Tried::Refused { reason }) => {
            format!("Not signed in: {reason}.")
        }
        Performed::Tried(Tried::Lacks { lacking }) => {
            format!("Not signed in. {}", lacking.sentence())
        }
        Performed::Done(_)
        | Performed::Unknown { .. }
        | Performed::Tried(
            Tried::Running { .. }
            | Tried::Unfinished { .. }
            | Tried::Fault { .. }
            | Tried::Told { .. },
        ) => String::new(),
    };
    suzatary_inbox::secretary::inbox::end(inbox, card, &transcript::writer(), at, performed)?;
    let fold = suzatary_inbox::secretary::inbox::fold(inbox)?;
    let Some(asked) = fold
        .objects()
        .find(|object| object.id == *card)
        .map(|object| object.asked.asked.clone())
    else {
        return Ok(None);
    };
    if !said.is_empty() {
        conversations::append(
            conversations,
            &asked.conversation,
            &suzatary_lines::secretary::spoken::noted(at, said, vec![asked.clone().into()]),
        )?;
    }
    Ok(Some(asked.conversation))
}

#[cfg(test)]
mod tests {
    use super::*;
    use suzatary_testkit::world::Fixed;

    fn at(minute: u32) -> NaiveDateTime {
        chrono::NaiveDate::from_ymd_opt(2026, 10, 17)
            .and_then(|day| day.and_hms_opt(9, minute, 0))
            .expect("an instant")
    }

    fn card(n: u8) -> ProposalId {
        ProposalId::new(format!("p{n:032x}")).expect("a proposal id")
    }

    const PROVIDER: Provider<'static> = Provider {
        name: "The provider",
        again: "tap the card to ask again",
    };

    fn begun(card_n: u8, by: &str) -> (State, Begun<()>) {
        let state = State::draw(&Fixed(card_n)).expect("a state");
        (
            state,
            Begun {
                card: card(card_n),
                by: Actor::new(by).expect("an actor"),
                until: at(10),
                via: Via::Browser,
                link: format!("https://provider.example.test/consent?card={card_n}"),
                sign_in: (),
            },
        )
    }

    /// A state is taken once, so a replayed code is never exchanged.
    #[test]
    fn a_state_is_taken_once() {
        let mut open = Open::default();
        let (state, begun) = begun(1, "ada");
        open.open(state.clone(), begun);
        let ada = Actor::new("ada").expect("an actor");
        assert!(matches!(open.take(&state, &ada, at(1)), Taken::Yours(_)));
        assert_eq!(open.take(&state, &ada, at(2)), Taken::Unknown);
    }

    /// A consent is the tapping actor's: another actor's callback closes it unread, and one
    /// past its time is lapsed.
    #[test]
    fn a_consent_is_the_tappers_and_lapses() {
        let mut open = Open::default();
        let (state, begun_one) = begun(1, "ada");
        open.open(state.clone(), begun_one);
        let eve = Actor::new("eve").expect("an actor");
        assert!(matches!(open.take(&state, &eve, at(1)), Taken::NotYours(_)));
        let (state, begun_two) = begun(2, "ada");
        open.open(state.clone(), begun_two);
        let ada = Actor::new("ada").expect("an actor");
        assert!(matches!(open.take(&state, &ada, at(10)), Taken::Lapsed(_)));
        let (_, begun_three) = begun(3, "ada");
        let (state, _) = begun(4, "ada");
        open.open(state, begun_three);
        open.lapse(at(9));
        assert!(open.opened(&card(3), &ada, Via::Browser, at(9)).is_ok());
        assert_eq!(
            open.opened(&card(3), &ada, Via::Browser, at(10)),
            Err(Shut::NotOpen),
            "a consent past its time opens nothing, also before the next sweep"
        );
        open.lapse(at(11));
        assert_eq!(open, Open::default());
    }

    /// A callback naming a state the box never drew, or one already taken, ends no card and
    /// reads no code, whether it carries a code or the provider's refusal.
    #[test]
    fn a_state_never_drawn_or_already_taken_ends_no_card() {
        let ada = Actor::new("ada").expect("an actor");
        let mut open = Open::default();
        let (state, begun) = begun(1, "ada");
        open.open(state.clone(), begun);
        let forged = State::draw(&Fixed(99)).expect("a state");
        for error in [None, Some("access_denied")] {
            assert_eq!(
                refused(&open.take(&forged, &ada, at(1)), error, PROVIDER),
                None
            );
        }
        let taken = open.take(&state, &ada, at(2));
        assert!(matches!(taken, Taken::Yours(_)));
        assert_eq!(
            refused(&taken, None, PROVIDER),
            None,
            "a code finishes its consent"
        );
        for error in [None, Some("access_denied")] {
            assert_eq!(
                refused(&open.take(&state, &ada, at(3)), error, PROVIDER),
                None
            );
        }
    }

    /// A consent counts from its tap and lapses at its bound, never before.
    #[test]
    fn a_consent_outlasts_a_slow_answer_and_a_slow_reader() {
        let tapped = at(0);
        let (state, begun) = begun(1, "ada");
        let begun = Begun {
            until: tapped + lasts(),
            ..begun
        };
        let ada = Actor::new("ada").expect("an actor");
        let mut open = Open::default();
        open.open(state.clone(), begun.clone());
        let back = tapped + chrono::Duration::minutes(2) + chrono::Duration::minutes(20);
        assert!(matches!(open.take(&state, &ada, back), Taken::Yours(_)));
        let mut open = Open::default();
        open.open(state.clone(), begun);
        assert!(matches!(
            open.take(&state, &ada, tapped + lasts()),
            Taken::Lapsed(_)
        ));
    }

    /// The app's word marks a consent only as a whole word of the agent, and the consent a card
    /// holds takes the client its own actor last opened it from.
    #[test]
    fn a_consent_takes_the_client_it_was_last_opened_from() {
        assert_eq!(Via::of_agent(Some("Mozilla/5.0 SuzataryPortal")), Via::App);
        for agent in [
            None,
            Some(""),
            Some("Mozilla/5.0"),
            Some("NotSuzataryPortal"),
        ] {
            assert_eq!(Via::of_agent(agent), Via::Browser, "{agent:?}");
        }
        let mut open = Open::default();
        let (state, begun) = begun(1, "ada");
        open.open(state.clone(), begun);
        let ada = Actor::new("ada").expect("an actor");
        let eve = Actor::new("eve").expect("an actor");
        assert_eq!(
            open.opened(&card(1), &ada, Via::App, at(1))
                .map(|begun| begun.via),
            Ok(Via::App)
        );
        assert_eq!(
            open.opened(&card(2), &ada, Via::App, at(1)),
            Err(Shut::NotOpen)
        );
        assert_eq!(
            open.opened(&card(1), &eve, Via::Browser, at(1)),
            Err(Shut::NotYours)
        );
        assert_eq!(
            open.take(&state, &ada, at(2))
                .begun()
                .map(|begun| begun.via),
            Some(Via::App),
            "another actor does not move where the callback lands"
        );
    }

    /// A card tapped again holds one consent: the earlier state finds nothing.
    #[test]
    fn a_card_tapped_again_closes_its_earlier_consent() {
        let mut open = Open::default();
        let (first, begun_one) = begun(1, "ada");
        open.open(first.clone(), begun_one.clone());
        let second = State::draw(&Fixed(99)).expect("a state");
        open.open(second.clone(), begun_one);
        let ada = Actor::new("ada").expect("an actor");
        assert_eq!(open.take(&first, &ada, at(1)), Taken::Unknown);
        assert!(matches!(open.take(&second, &ada, at(1)), Taken::Yours(_)));
    }
}
