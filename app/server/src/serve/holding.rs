//! Which of the writes a reader names the state it is answered from holds, said once for every
//! read, a 304 too: the todo chains and every store a tab holds are asked.
//!
//! The reader names its writes because heads would not tell it: a write with another on top is no
//! head, and every chain's heads are longer than most answers.

use axum::extract::{Request, State as Extracted};
use axum::http::{HeaderMap, HeaderValue, Method};
use axum::middleware::Next;
use axum::response::Response;
use prodrome_data::event::Hash;
use suzatary_base::refusal::Refusal;

use super::State;
use super::reply::refused;
use super::route::blocking;
use super::stores;

/// The writes the reader asks about, comma-separated.
pub const WROTE_HEADER: &str = "x-suzatary-wrote";
/// Those of them the answer's state holds, comma-separated.
pub const HOLDS_HEADER: &str = "x-suzatary-holds";

fn named(headers: &HeaderMap) -> Result<Vec<Hash>, Refusal> {
    headers
        .get_all(WROTE_HEADER)
        .iter()
        .flat_map(|value| value.as_bytes().split(|&b| b == b','))
        .map(|name| {
            Hash::new(String::from_utf8_lossy(name.trim_ascii()))
                .map_err(|e| Refusal::bad_request(format!("{WROTE_HEADER}: {e}")))
        })
        .collect()
}

fn listed(names: &[Hash]) -> Result<HeaderValue, Refusal> {
    let names: Vec<String> = names.iter().map(|name| name.to_hex()).collect();
    HeaderValue::try_from(names.join(",")).map_err(|e| Refusal::internal(e.to_string()))
}

/// Says on a GET's answer which of the named writes its state holds.
///
/// Read before the handler runs: a store only grows, so what it held then the answer's state holds.
pub(crate) async fn said(
    Extracted(state): Extracted<State>,
    request: Request,
    next: Next,
) -> Response {
    if request.method() != Method::GET || !request.headers().contains_key(WROTE_HEADER) {
        return next.run(request).await;
    }
    let holds = match named(request.headers()) {
        Ok(names) => {
            blocking(move || {
                let stored = stores::hold(&names, state.first.caps, &*state.asks);
                let chains = state.chains_read();
                let held: Vec<Hash> = names
                    .into_iter()
                    .zip(stored)
                    .filter(|(name, stored)| *stored || chains.holds(name))
                    .map(|(name, _)| name)
                    .collect();
                listed(&held)
            })
            .await
        }
        Err(refusal) => Err(refusal),
    };
    match holds {
        Ok(holds) => {
            let mut response = next.run(request).await;
            response.headers_mut().insert(HOLDS_HEADER, holds);
            response
        }
        Err(refusal) => refused(&refusal),
    }
}
