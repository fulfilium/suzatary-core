//! Sign-ins with Google: consents opened by a tapped card and finished by Google's callback.
//!
//! The callback is a GET with no CSRF triple; in its place stand the one-use state (RFC 6749
//! §10.12) and the gate's actor, which must be the actor who tapped.

use std::sync::{Arc, Mutex};
use std::time::Instant;
use suzatary_base::capability::Datetime;
use suzatary_io_mail::google::Grant;

use axum::response::Redirect;
use suzatary_base::capability::Entropy;
use suzatary_base::refusal::Refusal;
use suzatary_cards::secretary::google_sign_in::{self, Begun, Open, Outcome, Taken, Then, Via};
use suzatary_google::google::{RedirectUri, Scope, Scopes};
use suzatary_grant::{Callback, Code, State as Drawn, Verifier};
use suzatary_inbox::secretary::inbox::ProposalId;
use suzatary_inbox::secretary::responded::{Done, Performed, Tried};
use suzatary_inbox::secretary::stamp::stamp;
use suzatary_io_access::secrets::Resolves;
use suzatary_io_mail::google::Google;
use suzatary_mail::mail::account::Sync as Strategy;
use suzatary_mail::mail::address::EmailAddress;

use super::call::Call;
use super::guard::Reader;
use super::oauth::{Entering, locked, opened_link};
use super::params::{Asked, Params};
use super::{Chained, State};
use crate::gate::actor_of;
use prodrome_data::instant::instant_of;
use suzatary_connect::settings::{Configuration, Edits};
use suzatary_google::google;
use suzatary_plugin::Effects;

pub(crate) const BACK: &str = "/#/inbox";

/// The consents this server holds open.
pub struct Consenting {
    open: Mutex<Open<Begun>>,
    pub(crate) entering: Entering,
    google: Google,
    store: Arc<dyn Resolves + Send + Sync>,
    configuration: Arc<dyn Configuration>,
    redirect: Option<RedirectUri>,
    entropy: Arc<dyn Entropy + Send + Sync>,
}

impl Consenting {
    #[must_use]
    pub fn new(
        google: Google,
        store: Arc<dyn Resolves + Send + Sync>,
        configuration: Arc<dyn Configuration>,
        (effects, app_url): (Effects, &str),
    ) -> Self {
        Self {
            open: Mutex::default(),
            entering: Entering::new(Arc::clone(&configuration), effects, app_url),
            google,
            store,
            configuration,
            redirect: RedirectUri::of_app(app_url).ok(),
            entropy: Arc::new(suzatary_io_local::texts::SystemEntropy),
        }
    }

    fn table(&self) -> std::sync::MutexGuard<'_, Open<Begun>> {
        locked(&self.open)
    }

    /// How `account` syncs its mail, or `None` for an account the instance does not declare.
    fn declared(&self, account: &EmailAddress) -> Result<Option<Strategy>, String> {
        let declared = self
            .configuration
            .declared()
            .map_err(|failed| failed.to_string())?;
        Ok(declared
            .accounts
            .iter()
            .find(|held| held.email.is(account.as_str()))
            .map(|held| held.sync.clone()))
    }
}

impl google_sign_in::Consents for Consenting {
    fn redirect(&self) -> Option<&RedirectUri> {
        self.redirect.as_ref()
    }

    fn begin_grant(
        &self,
        card: &ProposalId,
        grant: &str,
        account: &EmailAddress,
        by: &prodrome_data::event::Actor,
        now: Datetime,
    ) -> Performed {
        self.entering.begin(card, (grant, account), by, now)
    }

    fn begin(
        &self,
        card: &ProposalId,
        account: &EmailAddress,
        scopes: &Scopes,
        by: &prodrome_data::event::Actor,
        now: Datetime,
        then: Then,
    ) -> Performed {
        let not_sent = |reason: String| Performed::Tried(Tried::NotSent { reason });
        match self.declared(account) {
            Ok(Some(_)) => {}
            Ok(None) => {
                return not_sent(format!(
                    "{account} is not an account the instance file declares"
                ));
            }
            Err(failed) => return not_sent(format!("the instance file does not read: {failed}")),
        }
        let Some(redirect) = self.redirect.clone() else {
            return not_sent(
                "the app's URL is not https, so Google cannot send you back to it".to_owned(),
            );
        };
        let client = match Grant::client(self.store.as_ref()) {
            Ok(Some(client)) => client,
            Ok(None) => {
                return not_sent(
                    "the box's Google client is not kept yet: paste it into its card first"
                        .to_owned(),
                );
            }
            Err(failed) => return not_sent(format!("the secret store did not answer: {failed}")),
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
        let link = match self.google.endpoints().flow().authorize(
            &client.id,
            redirect.as_str(),
            (&state, &verifier.challenge()),
            scopes.iter().map(Scope::as_str),
            account,
        ) {
            Ok(link) => link,
            Err(failed) => return not_sent(failed.to_string()),
        };
        let began = instant_of(now);
        let until = began + google_sign_in::lasts();
        let mut table = self.table();
        table.lapse(began);
        table.open(
            state,
            Begun {
                card: card.clone(),
                account: account.clone(),
                scopes: scopes.clone(),
                by: by.clone(),
                verifier,
                client,
                redirect,
                link,
                until,
                then,
                via: Via::Browser,
            },
        );
        Performed::Tried(Tried::Running {
            began: stamp(now),
            expires_at: prodrome_data::instant::iso(until),
        })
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

/// Runs `work` and logs how long it took, never what it handled.
fn timed<T>(step: &str, work: impl FnOnce() -> T) -> T {
    let began = Instant::now();
    let done = work();
    tracing::info!(
        "google sign-in: {step} in {} ms",
        began.elapsed().as_millis()
    );
    done
}

/// `GET /api/oauth/google/consent/{card}`: redirects the tapping actor to Google's consent page.
///
/// # Errors
/// [`Refusal::forbidden`] for another actor than the one who tapped, and [`Refusal::not_found`]
/// when the card holds no consent open.
pub(crate) fn consent(call: &Call<Reader, Card, ()>) -> Result<Redirect, Refusal> {
    let by = actor_of(&call.state.deployment, &call.admitted)?;
    opened_link(
        &call.state.consenting.open,
        &call.params,
        &by,
        "sign-in with Google",
    )
}

/// `GET /api/oauth/google/callback`: trades Google's code for the grant and ends the card.
///
/// # Errors
/// [`Refusal::forbidden`] for another actor than the one who tapped, and [`Refusal::bad_request`]
/// for a state no consent is open under. None of them reads a code.
pub(crate) fn callback(call: &Call<Reader, Callback, ()>) -> Result<Redirect, Refusal> {
    let state = &call.state;
    let by = actor_of(&state.deployment, &call.admitted)?;
    let consenting = &state.consenting;
    let now = state.first.caps.secretary.clock.now();
    tracing::info!(
        "google sign-in: callback received: {}",
        match &call.params {
            Callback::Code { .. } => "a code",
            Callback::Refused { .. } => "a refusal",
        }
    );
    let taken = consenting
        .table()
        .take(call.params.state(), &by, instant_of(now));
    let (card, performed) = match (&taken, &call.params) {
        (Taken::Yours(begun), Callback::Code { code, .. }) => (
            begun.card.clone(),
            state.editing(by.as_str(), |edits| {
                exchanged(state, edits, &consenting.google, begun, code)
            }),
        ),
        (_, Callback::Refused { error, .. }) => {
            match google_sign_in::refused(&taken, Some(error), google_sign_in::GOOGLE) {
                Some(ended) => ended,
                None => return Err(Refusal::bad_request(NOT_OPEN)),
            }
        }
        (_, Callback::Code { .. }) => {
            match google_sign_in::refused(&taken, None, google_sign_in::GOOGLE) {
                Some(ended) => ended,
                None => return Err(Refusal::bad_request(NOT_OPEN)),
            }
        }
    };
    let kept = if let (Taken::Yours(begun), Performed::Done(_)) = (&taken, &performed) {
        Some(suzatary_health::health::SourceKey::GoogleCalendar(
            suzatary_mail::mail::account_email::AccountEmail::folded(&begun.account),
        ))
    } else {
        None
    };
    let retrying = match &taken {
        Taken::Yours(begun) => Some(&**begun),
        Taken::Lapsed(begun) => Some(begun),
        Taken::Unknown | Taken::NotYours(_) => None,
    }
    .and_then(|begun| match &begun.then {
        Then::Retry { card, consent } => Some((card.clone(), begun.by.clone(), *consent)),
        Then::Ended => None,
    });
    timed("card ended", || ended(state, &card, now, performed.clone()))?;
    if let Some(calendars) = kept {
        state.checks.check(&calendars);
        state.notice();
    }
    let back = match retrying {
        Some((lacked, by, consent)) => {
            let caps = state.first.caps;
            let conversation = crate::secretary::routes::retry(
                &caps.secretary,
                (
                    state.edits.as_ref(),
                    &state.settables(),
                    state.acting.as_ref(),
                ),
                (&lacked, &by, consent),
                &performed,
            )?;
            state.notice();
            conversation.map_or_else(
                || BACK.to_owned(),
                |conversation| {
                    state.heard(&conversation);
                    format!("/#/secretary/{}", conversation.as_str())
                },
            )
        }
        None => BACK.to_owned(),
    };
    let back = match taken.begun().map(|begun| begun.via) {
        Some(Via::App) => {
            tracing::info!("google sign-in: redirect to the app");
            google_sign_in::app_link(&card, Outcome::of(&taken, &performed))
        }
        Some(Via::Browser) | None => {
            tracing::info!("google sign-in: redirect to the web app");
            back
        }
    };
    match taken {
        Taken::NotYours(_) => Err(Refusal::forbidden(
            "this sign-in with Google was begun by someone else, so nothing was kept",
        )),
        Taken::Unknown | Taken::Lapsed(_) | Taken::Yours(_) => Ok(Redirect::to(&back)),
    }
}

const NOT_OPEN: &str = "this sign-in with Google is not open: it was finished already, it was \
                        never begun on this box, or the box restarted since. Tap Sign in with \
                        Google on its card to begin again.";

/// Trade `code` for the grant and keep its refresh token under the account's name.
fn exchanged(
    state: &State,
    edits: &dyn Edits,
    google: &Google,
    begun: &Begun,
    code: &Code,
) -> Performed {
    let read = timed("code exchanged", || {
        google.exchange(
            &begun.client,
            code,
            &begun.verifier,
            &begun.redirect,
            &begun.account,
        )
    });
    let (performed, kept) = google_sign_in::exchanged(begun, read);
    let Some(kept) = kept else {
        return performed;
    };
    let not_sent = |reason: String| Performed::Tried(Tried::NotSent { reason });
    // A lieer account moves only on a consent for its mail, once the grant has read it.
    let moving = match state.consenting.declared(&begun.account) {
        Ok(sync) => {
            matches!(sync, Some(Strategy::Gmail)) && begun.scopes.contains(google::Scope::Mail)
        }
        Err(failed) => {
            return not_sent(format!(
                "Google granted it, and the instance file does not read, so nothing was kept: \
                 {failed}"
            ));
        }
    };
    if moving {
        let grant = Grant {
            account: begun.account.clone(),
            client: begun.client.clone(),
            refresh: kept.refresh.clone(),
            parts: kept.parts.clone(),
        };
        if let Err(failed) = timed("mailbox read", || google.mailbox(&grant)) {
            return not_sent(format!(
                "Google granted it, and reading {}'s mail through it failed ({failed}), so \
                 nothing was kept and lieer reads its mail as before; tap Sign in with Google to \
                 try again",
                begun.account
            ));
        }
    }
    let name = google::grant_name(&begun.account);
    let stored = timed("grant stored", || {
        suzatary_connect::settings::Settable::mint(&state.settables(), &name)
            .map_err(|failed| failed.to_string())
            .and_then(|name| state.secrets.write_secret(&name, &kept.print()))
    });
    if let Err(failed) = stored {
        return not_sent(format!(
            "Google granted it, and the secret store did not keep it: {failed}; tap Sign in with \
             Google to ask again"
        ));
    }
    if !moving {
        return performed;
    }
    let moved = suzatary_connect::connect::Connection::parse(
        "google",
        &[begun.account.as_str().to_owned()],
    )
    .map_err(|failed| failed.to_string())
    .and_then(|connection| {
        edits
            .add_connection(&connection)
            .map_err(|failed| failed.to_string())
    });
    match (moved, performed) {
        (Ok(()), Performed::Done(Done::Acted { what })) => Performed::Done(Done::Acted {
            what: format!(
                "{what}; its mail is read through this sign-in now, in place of lieer's own"
            ),
        }),
        (Ok(()), performed) => performed,
        (Err(failed), _) => not_sent(format!(
            "the grant is kept, and the instance file was not changed ({failed}), so lieer \
             reads {}'s mail as before; tap Sign in with Google to try again",
            begun.account
        )),
    }
}

pub(crate) fn ended(
    state: &State,
    card: &ProposalId,
    now: Datetime,
    performed: Performed,
) -> Result<(), Refusal> {
    let caps = state.first.caps;
    if let Some(conversation) = google_sign_in::end(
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
