//! How an answer goes on the wire, beyond a plain JSON 200.

use axum::extract::Request;
use axum::http::{StatusCode, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use serde::Serialize;
use suzatary_base::refusal::{Refusal, Status};

/// What a route's work returns.
pub(crate) trait Outcome: Send + 'static {
    fn outcome(self) -> Result<Response, Refusal>;
}

impl<O: IntoResponse + Send + 'static> Outcome for Result<O, Refusal> {
    fn outcome(self) -> Result<Response, Refusal> {
        self.map(IntoResponse::into_response)
    }
}

impl<T: Serialize + Send + 'static> Outcome for axum::Json<T> {
    fn outcome(self) -> Result<Response, Refusal> {
        Ok(self.into_response())
    }
}

impl Outcome for StatusCode {
    fn outcome(self) -> Result<Response, Refusal> {
        Ok(self.into_response())
    }
}

/// An answer that is a function of its URL alone, kept for good by the browser for this person
/// alone. [`kept`], outside the API's `no-store` layer, marks only this one, so every other
/// answer stays `no-store`. A wipe's `Clear-Site-Data` clears what was kept.
pub(crate) struct Immutable<T>(pub T);

/// A year, the longest a cache is asked to keep anything.
pub(crate) const IMMUTABLE: &str = "private, max-age=31536000, immutable";

#[derive(Debug, Clone, Copy)]
struct KeptForGood;

impl<T: IntoResponse> IntoResponse for Immutable<T> {
    fn into_response(self) -> Response {
        let mut response = self.0.into_response();
        response.extensions_mut().insert(KeptForGood);
        response
    }
}

/// Marks an [`Immutable`] answer to be kept for good, over the API layer's `no-store`.
pub(crate) async fn kept(request: Request, next: Next) -> Response {
    let mut response = next.run(request).await;
    if response.extensions().get::<KeptForGood>().is_some() {
        response.headers_mut().insert(
            header::CACHE_CONTROL,
            header::HeaderValue::from_static(IMMUTABLE),
        );
    }
    response
}

/// An answer whose bytes no tag may stand for, since a tag of a value is a guess's test.
/// [`super::validated::revalidated`] leaves it untagged.
pub(crate) struct Untagged<T>(pub T);

#[derive(Debug, Clone, Copy)]
pub(crate) struct NoTag;

impl<T: IntoResponse> IntoResponse for Untagged<T> {
    fn into_response(self) -> Response {
        let mut response = self.0.into_response();
        response.extensions_mut().insert(NoTag);
        response
    }
}

/// The sentence a refusal answered with, kept on its response for [`refused_posts`].
#[derive(Debug, Clone)]
struct Said(String);

/// A refusal on the wire: one body shape, the server's own sentence.
pub(crate) fn refused(refusal: &Refusal) -> Response {
    let mut response = (
        StatusCode::from_u16(refusal.status().code()).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
        axum::Json(refusal.payload()),
    )
        .into_response();
    response
        .extensions_mut()
        .insert(Said(refusal.message().to_owned()));
    match refusal.status() {
        Status::MethodNotAllowed => {
            response
                .headers_mut()
                .insert(header::ALLOW, header::HeaderValue::from_static("POST"));
        }
        // A 410 is cacheable by default, and a cached wipe would answer the new device the tab
        // comes back as. Clear only `cache` (the tab cannot reach it): not `storage`, which the
        // tab deletes itself, since a later 410 of the old page's would clear the new device's
        // key. `no-store` here too, since the gate sits outside the API's layer.
        Status::Wipe => {
            let headers = response.headers_mut();
            headers.insert(
                header::CACHE_CONTROL,
                header::HeaderValue::from_static("no-store"),
            );
            headers.insert(
                header::HeaderName::from_static("clear-site-data"),
                header::HeaderValue::from_static("\"cache\""),
            );
        }
        _ => {}
    }
    response
}

/// Whether a request posts objects to a chain or a store, the one write a replica hands over.
fn posts_objects(method: &axum::http::Method, path: &str) -> bool {
    method == axum::http::Method::POST && path.ends_with("/objects")
}

/// Logs each refused post of objects once, with its status and the box's sentence and never the
/// objects: a refusal here reaches the page alone, which keeps the writes unsent and says it once.
pub(crate) async fn refused_posts(request: Request, next: Next) -> Response {
    let posting = posts_objects(request.method(), request.uri().path())
        .then(|| (request.method().clone(), request.uri().path().to_owned()));
    let response = next.run(request).await;
    if let Some((method, path)) = posting
        && (response.status().is_client_error() || response.status().is_server_error())
    {
        let sentence = response
            .extensions()
            .get::<Said>()
            .map_or("no sentence", |said| said.0.as_str());
        tracing::warn!(
            "{method} {path} refused {}: {sentence}",
            response.status().as_u16()
        );
    }
    response
}
