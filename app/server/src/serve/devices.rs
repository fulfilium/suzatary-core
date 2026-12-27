//! `POST /api/devices/ask`, the one route a device nobody trusts yet may call.

use axum::Json;
use axum::http::StatusCode;
use prodrome_data::sign::PublicKey;
use suzatary_api::wire;
use suzatary_base::conversation_id::DEFAULT;
use suzatary_base::refusal::Refusal;
use suzatary_base::stamp::Stamp;
use suzatary_cards::wire::cards::{PhoneApp, PhoneWord};
use suzatary_health::health::{Healths, SourceKey};
use suzatary_io_local::nodes::Page;
use suzatary_signatures::signatures::{self, Code, Presented};

use super::State;
use super::body::{Body, MAX_ACT_BYTES};
use super::call::Call;
use super::guard::{Asker, Device};

/// What the device asks with. Either way the request is signed by the key it asks for, and that
/// is all it proves.
pub(crate) enum DeviceAsk {
    /// A card in the Inbox of a trusted device, which the owner taps.
    Card(PublicKey),
    /// The code the box printed.
    Code(Code),
}

impl Body for DeviceAsk {
    const CAP: usize = MAX_ACT_BYTES;

    type Wire = wire::DeviceAsked;

    fn parse(asked: wire::DeviceAsked, _: &State) -> Result<Self, Refusal> {
        match asked {
            wire::DeviceAsked::Key(card) => PublicKey::new(&card.key)
                .map(Self::Card)
                .map_err(|e| Refusal::bad_request(format!("key: {e}"))),
            wire::DeviceAsked::Code(pairing) => Code::typed(&pairing.code)
                .map(Self::Code)
                .map_err(|refused| Refusal::bad_request(refused.to_string())),
        }
    }
}

pub(crate) fn ask(call: &Call<Asker, (), DeviceAsk>) -> Result<Json<serde_json::Value>, Refusal> {
    match &call.body {
        DeviceAsk::Card(key) => card(call, key),
        DeviceAsk::Code(code) => pair(call, code),
    }
}

/// Files one Inbox card asking to trust the device as the gate's actor; trusting is the tap on
/// it from a device already trusted.
fn card(
    call: &Call<Asker, (), DeviceAsk>,
    key: &PublicKey,
) -> Result<Json<serde_json::Value>, Refusal> {
    // The request is signed by the key it asks for, so nobody files a card for a key they do
    // not hold.
    if call.guard.1 != *key {
        return Err(Refusal::forbidden(
            "a device asks for its own key: this request is signed by another",
        ));
    }
    let caps = call.state.first.caps;
    let index = crate::secretary::routes::ask_trust(caps, &call.guard.0, key)?;
    call.state.heard(&DEFAULT);
    Ok(Json(serde_json::json!({ "proposed": index })))
}

/// The key a code trusts is the one that signed the request, never a field of it, so a code
/// trusts only the device that typed it; neither the code nor its hash is logged. The same key
/// typing the same code again is trusted again, which repairs a trust that failed after the
/// code was used.
fn pair(
    call: &Call<Asker, (), DeviceAsk>,
    code: &Code,
) -> Result<Json<serde_json::Value>, Refusal> {
    let state = &call.state;
    let Asker(actor, device) = &call.guard;
    let pairings = &*state.pairings;
    let Some(keys) = state.keys.as_deref() else {
        return Err(Refusal::forbidden(
            "this box trusts no device by a code: it holds no root key to register one with",
        ));
    };
    let signatures::Keeping::Keyed(keyed) = state.keeping() else {
        return Err(Refusal::forbidden(
            "this box trusts no device by a code: every chain it mounts is public",
        ));
    };
    // Asked before the code is read, so a revoked key spends no try and no code.
    for chain in keyed.iter() {
        if signatures::revoked_for(chain.store, &keys.root().public(), actor, device)? {
            return Err(Refusal::forbidden(
                "This device's key was revoked, so no code can trust it again. Use a new key on \
                 this device (Settings, This device), then type the code.",
            ));
        }
    }
    let presented = signatures::present(pairings, code, actor, device, (state.wall)())?;
    match presented {
        Presented::Refused(refused) => Err(Refusal::forbidden(refused.said())),
        Presented::Matched => {
            for chain in keyed.iter() {
                signatures::trust(chain.store, keys.root(), actor, device)?;
            }
            tracing::info!(
                "paired: trusted the device key {} for {actor}",
                device.as_str()
            );
            let caps = state.first.caps;
            match crate::secretary::routes::withdraw_trusted(
                caps.secretary.inbox,
                keyed.first().store,
                &keys.root().public(),
                caps.secretary.clock.now(),
            ) {
                Ok(withdrawn) if !withdrawn.is_empty() => {
                    state.heard(&DEFAULT);
                }
                Ok(_) => {}
                Err(failed) => tracing::warn!("paired: its card: {}", failed.message()),
            }
            Ok(Json(serde_json::json!({ "trusted": device.as_str() })))
        }
    }
}

/// What a device says it holds, read once.
pub(crate) struct Reported(suzatary_api::device::Reported);

impl Body for Reported {
    const CAP: usize = MAX_ACT_BYTES;

    type Wire = wire::DeviceReport;

    fn parse(report: wire::DeviceReport, _: &State) -> Result<Self, Refusal> {
        suzatary_api::device::Reported::of(&report)
            .map(Self)
            .map_err(Refusal::bad_request)
    }
}

/// `POST /api/devices/report`: the latest report of the device that signed it becomes its
/// source's result, and its page's build is kept. A route of its own, so a report shares the fate of no
/// store.
pub(crate) fn report(call: &Call<Device, (), Reported>) -> Result<StatusCode, Refusal> {
    let Device(key) = &call.guard;
    let Reported(reported) = &call.body;
    let at = (call.state.wall)().naive_utc();
    call.state
        .sources
        .join(&Healths::one(
            SourceKey::Device(key.clone()),
            at,
            reported.outcome,
            &reported.words,
        ))
        .map_err(|failed| Refusal::internal(format!("the sources' health register: {failed}")))?;
    call.state.nodes.reported(
        key,
        &Page {
            build: reported.build.clone(),
            reported: Stamp(at),
        },
    )?;
    // A page the app has not spoken to yet leaves what the box last heard, and a word said
    // again keeps the time it was first said.
    if reported.app != PhoneApp::Unheard {
        let words = |failed| Refusal::internal(format!("the phone apps' words: {failed}"));
        let held = call.state.phone_words.all().map_err(words)?;
        if held
            .get(key.as_str())
            .is_none_or(|word| word.app != reported.app)
        {
            let word = PhoneWord {
                at,
                app: reported.app.clone(),
            };
            call.state
                .phone_words
                .hear(key.as_str(), word)
                .map_err(words)?;
        }
    }
    Ok(StatusCode::NO_CONTENT)
}
