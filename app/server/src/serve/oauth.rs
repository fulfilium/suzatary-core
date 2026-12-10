//! Sign-ins of a table's authorization-code grant: consents opened by a tapped card and finished
//! by the provider's callback.
//!
//! The rules are those of [`super::google`]: the callback is a GET with no CSRF triple, and in its
//! place stand the one-use state (RFC 6749 §10.12) and the gate's actor, which must be the actor
//! who tapped. The grant is named by the card, the table is found from the grant, and the refresh
//! token is kept under the grant's own name through [`Tables`].

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use axum::response::Redirect;
use chrono::NaiveDateTime;
use prodrome_data::event::Actor;
use prodrome_data::instant::{instant_of, iso};
use suzatary_base::capability::{Datetime, Entropy};
use suzatary_base::refusal::Refusal;
use suzatary_cards::secretary::consent::{
    self, Consents, Open, Outcome, Pending, Provider, Taken, Via,
};
use suzatary_connect::settings::Configuration;
use suzatary_grant::{Callback, Code, State as Drawn, Verifier};
use suzatary_inbox::secretary::inbox::ProposalId;
use suzatary_inbox::secretary::responded::{Done, Performed, Tried};
use suzatary_inbox::secretary::stamp::stamp;
use suzatary_io_mail::tables::{CodeBegun, Tables};
use suzatary_mail::mail::account::Sync as Strategy;
use suzatary_mail::mail::address::EmailAddress;
use suzatary_plugin::{CodeSignIn, Effects};

use super::call::Call;
use super::guard::Reader;
use super::params::{Asked, Params};
use super::{Chained, State};
use crate::gate::actor_of;

pub(crate) const BACK: &str = "/#/inbox";

/// What the owner is told when a callback ends a card and the provider is no one in particular.
const PROVIDER: Provider<'static> = Provider {
    name: "The provider",
    again: "tap the account's sign-in card to ask the provider again",
};

const NOT_OPEN: &str = "this sign-in is not open: it was finished already, it was never begun on \
                        this box, or the box restarted since. Tap the account's sign-in card to \
                        begin again.";

/// One consent of a table's grant, held in memory alone so that no verifier is ever written down.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Entered {
    card: ProposalId,
    by: Actor,
    sign_in: CodeSignIn,
    link: String,
    until: NaiveDateTime,
    via: Via,
}

// The link carries the state, and the sign-in the verifier, so neither is printed.
impl std::fmt::Debug for Entered {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Entered")
            .field("card", &self.card)
            .field("by", &self.by)
            .field("account", self.sign_in.account())
            .field("until", &self.until)
            .field("via", &self.via)
            .finish_non_exhaustive()
    }
}

impl Pending for Entered {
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

/// The consents of table grants this server holds open.
pub struct Entering {
    open: Mutex<Open<Entered>>,
    configuration: Arc<dyn Configuration>,
    effects: Effects,
    redirect: Result<suzatary_grant::Redirect, String>,
    entropy: Arc<dyn Entropy + Send + Sync>,
}

/// A held table, tolerating a thread that panicked while it held one.
pub(crate) fn locked<B>(table: &Mutex<Open<B>>) -> MutexGuard<'_, Open<B>> {
    table.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Entering {
    #[must_use]
    pub fn new(configuration: Arc<dyn Configuration>, effects: Effects, app_url: &str) -> Self {
        Self {
            open: Mutex::default(),
            configuration,
            effects,
            redirect: suzatary_grant::Redirect::of_app(app_url, suzatary_grant::CALLBACK),
            entropy: Arc::new(suzatary_io_local::texts::SystemEntropy),
        }
    }

    /// The plugin tables as the instance file declares them now, and the roster's account `email`
    /// when its table declares `grant`.
    fn table_of(&self, grant: &str, email: &EmailAddress) -> Result<Tables, String> {
        let declared = self
            .configuration
            .declared()
            .map_err(|failed| format!("the instance file does not read: {failed}"))?;
        let held = declared
            .accounts
            .iter()
            .find(|held| held.email.is(email.as_str()))
            .ok_or_else(|| format!("{email} is not an account the instance file declares"))?;
        let reads = match &held.sync {
            Strategy::Plugin(by) => (declared.plugins.iter())
                .find(|manifest| manifest.name().as_str() == by.plugin)
                .is_some_and(|manifest| manifest.allowed().granted(grant).is_some()),
            Strategy::Proton(_) => false,
        };
        if !reads {
            return Err(format!("{email}'s table declares no grant {grant}"));
        }
        Ok(Tables::new(declared.plugins, self.effects.clone()))
    }

    /// Begins the consent of `grant` for `account`, which `card` opens for the actor `by`.
    pub(crate) fn begin(
        &self,
        card: &ProposalId,
        (grant, account): (&str, &EmailAddress),
        by: &Actor,
        now: Datetime,
    ) -> Performed {
        let not_sent = |reason: String| Performed::Tried(Tried::NotSent { reason });
        let redirect = match &self.redirect {
            Ok(redirect) => redirect,
            Err(why) => return not_sent(why.clone()),
        };
        let tables = match self.table_of(grant, account) {
            Ok(tables) => tables,
            Err(why) => return not_sent(why),
        };
        let (state, verifier) = match (
            Drawn::draw(self.entropy.as_ref()),
            Verifier::draw(self.entropy.as_ref()),
        ) {
            (Ok(state), Ok(verifier)) => (state, verifier),
            (Err(failed), _) | (_, Err(failed)) => {
                return not_sent(format!("no state could be drawn: {failed}"));
            }
        };
        let consent = tables.begin_code_sign_in(grant, account, redirect, (&state, verifier));
        let (sign_in, link) = match consent {
            Ok(CodeBegun::Ask { sign_in, link }) => (*sign_in, link),
            Ok(CodeBegun::Held) => {
                return Performed::Done(Done::Acted {
                    what: format!("{account} already holds every part its uses need"),
                });
            }
            Err(failed) => return not_sent(failed.to_string()),
        };
        let began = instant_of(now);
        let until = began + consent::lasts();
        let mut open = locked(&self.open);
        open.lapse(began);
        open.open(
            state,
            Entered {
                card: card.clone(),
                by: by.clone(),
                sign_in,
                link,
                until,
                via: Via::Browser,
            },
        );
        Performed::Tried(Tried::Running {
            began: stamp(now),
            expires_at: iso(until),
        })
    }

    /// Trades `code` for the grant of `entered` and keeps it under the grant's name.
    fn exchanged(&self, entered: &Entered, code: &Code) -> Performed {
        let not_sent = |reason: String| Performed::Tried(Tried::NotSent { reason });
        let account = entered.sign_in.account().clone();
        match entered.sign_in.clone().finish(code, &self.effects) {
            Ok(kept) => {
                let parts = kept.parts.iter().cloned().collect::<Vec<_>>().join(", ");
                let what = if kept.left_out.is_empty() {
                    format!("signed {account} in: {parts}")
                } else {
                    format!(
                        "signed {account} in: {parts}; not {}, which you left unticked on the \
                         provider's page: tap its sign-in card to grant them",
                        kept.left_out.iter().cloned().collect::<Vec<_>>().join(", ")
                    )
                };
                Performed::Done(Done::Acted { what })
            }
            Err(failed) => not_sent(format!(
                "no grant came of the sign-in: {failed}; {}",
                PROVIDER.again
            )),
        }
    }
}

/// Sends the actor who tapped `card` on to the provider's page of the consent it holds open.
///
/// # Errors
/// [`Refusal::forbidden`] for another actor than the one who tapped, and [`Refusal::not_found`]
/// when the card holds no consent open.
pub(crate) fn opened_link<B: Pending>(
    table: &Mutex<Open<B>>,
    card: &Card,
    by: &Actor,
    said: &str,
) -> Result<Redirect, Refusal> {
    let mut open = locked(table);
    let Some(begun) = open.opened(&card.id, card.via) else {
        return Err(Refusal::not_found(format!(
            "this card holds no {said} open: tap its sign-in button to open one"
        )));
    };
    if begun.by() != by {
        return Err(Refusal::forbidden(format!(
            "this {said} was opened by someone else"
        )));
    }
    tracing::info!(
        "{said}: consent opened: card {}, actor {}, from the {}",
        begun.card().as_str(),
        by.as_str(),
        card.via.kind()
    );
    Ok(Redirect::to(begun.link()))
}

/// `GET /api/oauth/consent/{card}`: redirects the tapping actor to the provider's consent page.
///
/// # Errors
/// See [`opened_link`].
pub(crate) fn consent(call: &Call<Reader, Card, ()>) -> Result<Redirect, Refusal> {
    let by = actor_of(&call.state.deployment, &call.admitted)?;
    opened_link(&call.state.entering.open, &call.params, &by, "sign-in")
}

/// `GET /api/oauth/callback`: trades the provider's code for the grant and ends the card.
///
/// # Errors
/// [`Refusal::forbidden`] for another actor than the one who tapped, and [`Refusal::bad_request`]
/// for a state no consent is open under. None of them reads a code.
pub(crate) fn callback(call: &Call<Reader, Callback, ()>) -> Result<Redirect, Refusal> {
    let state = &call.state;
    let by = actor_of(&state.deployment, &call.admitted)?;
    let entering = &state.entering;
    let now = state.first.caps.secretary.clock.now();
    let taken = locked(&entering.open).take(call.params.state(), &by, instant_of(now));
    let error = match &call.params {
        Callback::Refused { error, .. } => Some(error.as_str()),
        Callback::Code { .. } => None,
    };
    let (card, performed) = match (&taken, &call.params) {
        (Taken::Yours(entered), Callback::Code { code, .. }) => {
            (entered.card.clone(), entering.exchanged(entered, code))
        }
        (_, Callback::Refused { .. } | Callback::Code { .. }) => {
            consent::refused(&taken, error, PROVIDER)
                .ok_or_else(|| Refusal::bad_request(NOT_OPEN))?
        }
    };
    ended(state, &card, now, performed.clone())?;
    let back = match taken.begun().map(Pending::via) {
        Some(Via::App) => consent::app_link(&card, Outcome::of(&taken, &performed)),
        Some(Via::Browser) | None => BACK.to_owned(),
    };
    match taken {
        Taken::NotYours(_) => Err(Refusal::forbidden(
            "this sign-in was begun by someone else, so nothing was kept",
        )),
        Taken::Unknown | Taken::Lapsed(_) | Taken::Yours(_) => Ok(Redirect::to(&back)),
    }
}

impl Params for Callback {
    fn parse(asked: &Asked, _: &Chained) -> Result<Self, Refusal> {
        Callback::of_query(
            asked.query("state"),
            asked.query("code"),
            asked.query("error"),
        )
        .map_err(Refusal::bad_request)
    }
}

pub(crate) struct Card {
    pub(crate) id: ProposalId,
    pub(crate) via: Via,
}

impl Params for Card {
    fn parse(asked: &Asked, _: &Chained) -> Result<Self, Refusal> {
        let id = ProposalId::new(asked.segment("card")?)
            .map_err(|refused| Refusal::bad_request(refused.to_string()))?;
        Ok(Card {
            id,
            via: Via::of_agent(asked.agent()),
        })
    }
}

/// Ends `card` as the box and tells its conversation how it went.
///
/// # Errors
/// The inbox's or the conversation's.
pub(crate) fn ended(
    state: &State,
    card: &ProposalId,
    now: Datetime,
    performed: Performed,
) -> Result<(), Refusal> {
    let caps = state.first.caps;
    if let Some(conversation) = consent::end(
        caps.secretary.conversations,
        caps.secretary.inbox,
        card,
        now,
        performed,
    )? {
        state.heard(&conversation);
    }
    state.notice();
    Ok(())
}

impl Consents for Entering {
    fn begin_grant(
        &self,
        card: &ProposalId,
        grant: &str,
        account: &EmailAddress,
        by: &Actor,
        now: Datetime,
    ) -> Performed {
        self.begin(card, (grant, account), by, now)
    }
}
