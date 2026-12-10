//! The Google consents the box holds open, each begun by a tapped card and bound to the actor who
//! tapped it; in memory alone, so no verifier is ever written down.

use std::collections::BTreeMap;
use suzatary_base::capability::Datetime;
use suzatary_lines::secretary::{conversations, transcript};

use chrono::NaiveDateTime;
use prodrome_data::event::Actor;

use suzatary_google::google::KeptGrant;
use suzatary_google::google::{RedirectUri, Scope, Scopes};
use suzatary_grant::{Client, Exchanged, State, Verifier};
use suzatary_inbox::secretary::inbox::ProposalId;
use suzatary_inbox::secretary::responded::{Done, Performed, Tried};
use suzatary_mail::mail::address::EmailAddress;
use suzatary_mail::mail::oauth::OauthError;

/// How long a consent stays open from the tap that began it, the moment the card's "open until"
/// names, so a slow answer and Google's warning pages do not cut it short; the state is held in
/// memory and taken once by the actor who tapped, and the bound closes a consent link left in a
/// browser's history.
#[must_use]
pub fn lasts() -> chrono::Duration {
    chrono::Duration::minutes(LASTS_MINUTES)
}

pub(crate) const LASTS_MINUTES: i64 = 30;

/// One open consent. Its `Debug` redacts the link, which carries the state in the clear.
#[derive(Clone, PartialEq, Eq)]
pub struct Begun {
    pub card: ProposalId,
    pub account: EmailAddress,
    pub scopes: Scopes,
    /// Only a callback from this actor is read.
    pub by: Actor,
    /// The verifier its challenge was made from.
    pub verifier: Verifier,
    pub client: Client,
    pub redirect: RedirectUri,
    pub link: String,
    /// When it lapses, UTC.
    pub until: NaiveDateTime,
    /// What the callback does beside ending `card`.
    pub then: Then,
    /// Where the consent was last opened, which decides where its callback sends the owner.
    pub via: Via,
}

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
    pub fn of<B>(taken: &Taken<B>, performed: &Performed) -> Self {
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

/// What a kept grant is for beside its sign-in card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Then {
    /// Nothing: the sign-in card's own tap began the consent.
    Ended,
    /// Perform `card` again under the fix tap's `consent`.
    Retry {
        card: ProposalId,
        consent: suzatary_mail::mail::oauth::Consent,
    },
}

impl std::fmt::Debug for Begun {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Begun")
            .field("card", &self.card)
            .field("account", &self.account)
            .field("scopes", &self.scopes)
            .field("by", &self.by)
            .field("verifier", &self.verifier)
            .field("client", &self.client)
            .field("redirect", &self.redirect)
            .field("link", &"<redacted>")
            .field("until", &self.until)
            .field("then", &self.then)
            .field("via", &self.via)
            .finish()
    }
}

/// What a consent that is open tells the table which holds it.
pub trait Pending {
    fn card(&self) -> &ProposalId;
    /// Only a callback from this actor is read.
    fn by(&self) -> &Actor;
    /// When it lapses, UTC.
    fn until(&self) -> NaiveDateTime;
    /// Whether `card` is its sign-in card or the card it performs again.
    fn names(&self, card: &ProposalId) -> bool;
    /// Records where the consent was last opened from.
    fn opened_from(&mut self, via: Via);
    /// Where the consent was last opened from.
    fn via(&self) -> Via;
    /// The provider's consent page, which carries the state in the clear.
    fn link(&self) -> &str;
}

impl Pending for Begun {
    fn card(&self) -> &ProposalId {
        &self.card
    }

    fn by(&self) -> &Actor {
        &self.by
    }

    fn until(&self) -> NaiveDateTime {
        self.until
    }

    fn names(&self, card: &ProposalId) -> bool {
        self.card == *card
            || matches!(&self.then, Then::Retry { card: lacked, .. } if lacked == card)
    }

    fn opened_from(&mut self, via: Via) {
        self.via = via;
    }

    fn via(&self) -> Via {
        self.via
    }

    fn link(&self) -> &str {
        &self.link
    }
}

/// What a callback's state found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Taken<B> {
    /// Never drawn here, already used, or closed by a restart.
    Unknown,
    /// A consent past its time.
    Lapsed(B),
    /// A consent another actor began.
    NotYours(B),
    /// The consent the callback finishes.
    Yours(Box<B>),
}

/// The consents of one kind that the box holds open, by their state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Open<B>(BTreeMap<State, B>);

impl<B> Default for Open<B> {
    fn default() -> Self {
        Self(BTreeMap::new())
    }
}

impl<B> Taken<B> {
    /// The consent the callback found, whoever it belonged to.
    #[must_use]
    pub fn begun(&self) -> Option<&B> {
        match self {
            Taken::Unknown => None,
            Taken::Lapsed(begun) | Taken::NotYours(begun) => Some(begun),
            Taken::Yours(begun) => Some(begun),
        }
    }
}

impl<B: Pending> Open<B> {
    /// Closes any consent the same card held, so the earlier link opens nothing.
    pub fn open(&mut self, state: State, begun: B) {
        self.0.retain(|_, held| held.card() != begun.card());
        self.0.insert(state, begun);
    }

    /// Marks the consent `card` began as opened from `via`, and returns it.
    pub fn opened(&mut self, card: &ProposalId, via: Via) -> Option<&B> {
        let begun = self.0.values_mut().find(|begun| begun.names(card))?;
        begun.opened_from(via);
        Some(begun)
    }

    /// The consent `card` began or is retried by, held past its lapse until read.
    #[must_use]
    pub fn begun(&self, card: &ProposalId) -> Option<&B> {
        self.0.values().find(|begun| begun.names(card))
    }

    /// The state is closed whatever it finds, so a replayed code finds nothing.
    pub fn take(&mut self, state: &State, by: &Actor, now: NaiveDateTime) -> Taken<B> {
        match self.0.remove(state) {
            None => Taken::Unknown,
            Some(begun) if begun.by() != by => Taken::NotYours(begun),
            Some(begun) if now >= begun.until() => Taken::Lapsed(begun),
            Some(begun) => Taken::Yours(Box::new(begun)),
        }
    }

    /// Closes every lapsed consent, returning its card.
    pub fn lapse(&mut self, now: NaiveDateTime) -> Vec<ProposalId> {
        let (lapsed, open): (BTreeMap<_, _>, BTreeMap<_, _>) = std::mem::take(&mut self.0)
            .into_iter()
            .partition(|(_, begun)| now >= begun.until());
        self.0 = open;
        lapsed
            .into_values()
            .map(|begun| begun.card().clone())
            .collect()
    }
}

/// In no capability record, so only a tap begins a consent and only the callback finishes one.
pub trait Consents: Sync {
    fn redirect(&self) -> Option<&RedirectUri>;

    /// Running until it lapses, or why it could not begin.
    fn begin(
        &self,
        card: &ProposalId,
        account: &EmailAddress,
        scopes: &Scopes,
        by: &Actor,
        now: Datetime,
        then: Then,
    ) -> Performed;

    /// The same for the authorization-code grant named `grant`, found in the table that declares
    /// it.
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

/// The built-in Google path's words.
pub const GOOGLE: Provider<'static> = Provider {
    name: "Google",
    again: "tap Sign in with Google to ask Google again",
};

/// How the card ends, and the grant to keep, which `keeps` decides.
#[must_use]
pub fn exchanged(
    begun: &Begun,
    read: Result<Exchanged, OauthError>,
) -> (Performed, Option<KeptGrant>) {
    let read = read.map(|exchanged| {
        let parts = Scopes::held(exchanged.granted.iter().map(String::as_str))
            .filter(|parts| keeps(&begun.scopes, parts));
        (exchanged.refresh, parts)
    });
    match read {
        Ok((refresh, Some(parts))) => {
            let what = match begun.scopes.missing(&parts) {
                None => format!(
                    "signed {} in with Google: {}",
                    begun.account,
                    parts.sentence()
                ),
                Some(left) => format!(
                    "signed {} in with Google: {}; not {}, which you left unticked on Google's \
                     page, and which a card of its own asks for alone",
                    begun.account,
                    parts.sentence(),
                    left.sentence()
                ),
            };
            (
                Performed::Done(Done::Acted { what }),
                Some(KeptGrant { parts, refresh }),
            )
        }
        Ok((_, None)) => (
            Performed::Tried(Tried::NotSent {
                reason: format!(
                    "Google granted no access to {}'s {}, which you left unticked on its page, \
                     so nothing was kept; {} and tick it",
                    begun.account,
                    if begun.scopes.contains(Scope::Mail) {
                        "mail"
                    } else {
                        "calendars"
                    },
                    GOOGLE.again
                ),
            }),
            None,
        ),
        Err(failed) => (
            Performed::Tried(Tried::NotSent {
                reason: format!("no grant came of the sign-in: {failed}; {}", GOOGLE.again),
            }),
            None,
        ),
    }
}

/// Kept when it holds the mail wherever the consent asked for it, and some part asked for.
fn keeps(asked: &Scopes, parts: &Scopes) -> bool {
    (!asked.contains(Scope::Mail) || parts.contains(Scope::Mail))
        && asked.missing(parts).as_ref() != Some(asked)
}

/// How a callback that finished no consent ends the card it found.
#[must_use]
pub fn refused<B: Pending>(
    taken: &Taken<B>,
    error: Option<&str>,
    provider: Provider<'_>,
) -> Option<(ProposalId, Performed)> {
    let Provider { name, again } = provider;
    let ended = |begun: &B, why: String| {
        Some((
            begun.card().clone(),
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
        Performed::Tried(Tried::Lacks(lacking)) => format!("Not signed in. {}", lacking.sentence()),
        Performed::Done(_)
        | Performed::Unknown { .. }
        | Performed::Tried(Tried::Running { .. } | Tried::Unfinished { .. }) => String::new(),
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
    use suzatary_grant::{ClientId, ClientSecret};
    use suzatary_testkit::world::Fixed;

    fn at(minute: u32) -> NaiveDateTime {
        chrono::NaiveDate::from_ymd_opt(2026, 10, 17)
            .and_then(|day| day.and_hms_opt(9, minute, 0))
            .expect("an instant")
    }

    fn card(n: u8) -> ProposalId {
        ProposalId::new(format!("p{n:032x}")).expect("a proposal id")
    }

    fn begun(card_n: u8, by: &str) -> (State, Begun) {
        let state = State::draw(&Fixed(card_n)).expect("a state");
        (
            state,
            Begun {
                card: card(card_n),
                account: EmailAddress::new("ada@example.test").expect("an address"),
                scopes: Scopes::all(),
                by: Actor::new(by).expect("an actor"),
                verifier: Verifier::draw(&Fixed(200)).expect("a verifier"),
                client: Client {
                    id: ClientId::parse("1-a.apps.googleusercontent.com").expect("an id"),
                    secret: ClientSecret::parse("GOCSPX-x").expect("a secret"),
                },
                redirect: RedirectUri::of_app("https://box.example.test").expect("a callback"),
                link: format!("https://accounts.google.com/o/oauth2/v2/auth?card={card_n}"),
                until: at(10),
                then: Then::Ended,
                via: Via::Browser,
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
        assert!(open.begun(&card(3)).is_some());
        assert_eq!(open.lapse(at(11)), vec![card(3)]);
        assert_eq!(open.begun(&card(3)), None);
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
                refused(&open.take(&forged, &ada, at(1)), error, GOOGLE),
                None
            );
        }
        let taken = open.take(&state, &ada, at(2));
        assert!(matches!(taken, Taken::Yours(_)));
        assert_eq!(
            refused(&taken, None, GOOGLE),
            None,
            "a code finishes its consent"
        );
        for error in [None, Some("access_denied")] {
            assert_eq!(
                refused(&open.take(&state, &ada, at(3)), error, GOOGLE),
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

    /// Nothing a consent's `Debug` prints holds its state or its verifier.
    #[test]
    fn a_consent_prints_neither_its_state_nor_its_verifier() {
        let (state, begun) = begun(1, "ada");
        let link = format!("{}&state={}", begun.link, state.as_str());
        let begun = Begun { link, ..begun };
        let mut open = Open::default();
        open.open(state.clone(), begun.clone());
        for printed in [format!("{begun:?}"), format!("{open:?}")] {
            assert!(!printed.contains(state.as_str()), "{printed}");
            assert!(!printed.contains(begun.verifier.expose()), "{printed}");
            assert!(!printed.contains("GOCSPX-x"), "{printed}");
        }
    }

    /// The app's word marks a consent only as a whole word of the agent, and the consent a card
    /// holds takes the client it was last opened from.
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
        open.open(state, begun);
        assert_eq!(
            open.opened(&card(1), Via::App).map(|begun| begun.via),
            Some(Via::App)
        );
        assert_eq!(open.opened(&card(2), Via::App), None);
        assert_eq!(open.begun(&card(1)).map(|begun| begun.via), Some(Via::App));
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

    /// A grant lacking what its consent must have keeps nothing; one lacking a part says so.
    #[test]
    fn a_grant_is_kept_only_with_its_mail_and_says_what_was_left_out() {
        let (_, begun) = begun(1, "ada");
        let grant = |parts: &[Scope]| Exchanged {
            refresh: suzatary_grant::RefreshToken::parse("1//r").expect("a token"),
            granted: parts.iter().map(|part| part.as_str().to_owned()).collect(),
            account: begun.account.clone(),
        };
        let (all, kept) = exchanged(&begun, Ok(grant(&Scope::ALL)));
        assert!(kept.is_some());
        assert!(
            matches!(all, Performed::Done(Done::Acted { ref what }) if !what.contains("unticked"))
        );
        let (some, kept) = exchanged(&begun, Ok(grant(&[Scope::Mail])));
        assert!(kept.is_some());
        assert!(
            matches!(some, Performed::Done(Done::Acted { ref what }) if what.contains("not its calendars")),
            "{some:?}"
        );
        let (none, kept) = exchanged(&begun, Ok(grant(&[Scope::Calendar])));
        assert!(kept.is_none());
        assert!(matches!(none, Performed::Tried(Tried::NotSent { .. })));
        let calendar = Begun {
            scopes: Scopes::of([Scope::Calendar]).expect("a part"),
            ..begun.clone()
        };
        let (_, kept) = exchanged(&calendar, Ok(grant(&[Scope::Calendar])));
        assert_eq!(kept.map(|kept| kept.parts), Scopes::of([Scope::Calendar]));
        let (unticked, kept) = exchanged(&calendar, Ok(grant(&[Scope::Mail])));
        assert!(kept.is_none());
        assert!(
            matches!(unticked, Performed::Tried(Tried::NotSent { ref reason }) if reason.contains("calendars")),
            "{unticked:?}"
        );
    }
}
