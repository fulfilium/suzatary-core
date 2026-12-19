//! The page fetcher behind `suzatary_services::web::Web`: GET only, no cookies or
//! credentials, a timeout, a bounded body, no redirect followed, over [`Ureq::public_only`],
//! which refuses any name resolving off the public internet.

use std::time::Duration;

use suzatary_services::web::{WebAnswer, WebFailure};

use suzatary_io_access::http::{Http, HttpError, Req, Ureq};

/// Bytes.
const MAX_BODY: u64 = 2 * 1024 * 1024;

/// The most text handed back to the model, in characters.
pub const MAX_TEXT: usize = 60_000;

#[derive(Debug, Clone)]
pub struct Fetcher {
    http: Ureq,
    timeout: Duration,
}

impl Fetcher {
    #[must_use]
    pub fn new(timeout: Duration) -> Self {
        Self {
            http: Ureq::public_only(),
            timeout,
        }
    }

    /// The page at `url`, as text.
    ///
    /// # Errors
    /// [`WebFailure::Refused`] when the name resolves to a private address.
    pub fn page(&self, url: &str) -> Result<WebAnswer, WebFailure> {
        let page = self.get(url)?;
        let text = if let Some(location) =
            page.location.filter(|_| (300..400).contains(&page.status))
        {
            format!(
                "HTTP {} redirect to {location}. Redirects are not followed; that address is a new \
                 request.",
                page.status
            )
        } else if page.kind.contains("html") {
            capped(&suzatary_io_mail::mailbox::text::html_to_text(&page.body))
        } else if page.kind.starts_with("text/")
            || page.kind.contains("json")
            || page.kind.contains("xml")
        {
            capped(&page.body)
        } else {
            format!(
                "HTTP {}: {} is not a page this box reads as text",
                page.status, page.kind
            )
        };
        Ok(WebAnswer {
            url: url.to_owned(),
            status: page.status,
            text,
        })
    }

    fn get(&self, url: &str) -> Result<Got, WebFailure> {
        let resp = self
            .http
            .send(
                Req::get(url)
                    .header("User-Agent", "Mozilla/5.0 (compatible; suzatary-secretary)")
                    .timeout(self.timeout)
                    .limit(MAX_BODY),
            )
            .map_err(|error| failure(&error))?;
        Ok(Got {
            status: resp.status,
            kind: resp
                .header("content-type")
                .unwrap_or_default()
                .to_ascii_lowercase(),
            location: resp.header("location").map(str::to_owned),
            body: resp.text(),
        })
    }
}

struct Got {
    status: u16,
    kind: String,
    location: Option<String>,
    body: String,
}

fn failure(error: &HttpError) -> WebFailure {
    match error {
        HttpError::Private { .. } => WebFailure::Refused(error.to_string()),
        HttpError::NotSent(_) | HttpError::TimedOut(_) | HttpError::Lost(_) => {
            WebFailure::Unreachable(error.to_string())
        }
    }
}

fn capped(text: &str) -> String {
    if text.chars().count() <= MAX_TEXT {
        return text.to_owned();
    }
    let kept: String = suzatary_base::spelling::shorten(text, MAX_TEXT).to_owned();
    format!("{kept}\n\n[cut at {MAX_TEXT} characters]")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Classified by type, never by the error's words.
    #[test]
    fn only_a_private_address_is_refused() {
        let private = HttpError::Private {
            host: "intranet.test".to_owned(),
            ip: std::net::IpAddr::from([10, 0, 0, 1]),
        };
        assert_eq!(failure(&private), WebFailure::Refused(private.to_string()));
        let worded = "x resolves to 10.0.0.1, which is not on the public internet".to_owned();
        for other in [
            HttpError::NotSent(worded.clone()),
            HttpError::TimedOut(worded.clone()),
            HttpError::Lost(worded.clone()),
        ] {
            assert_eq!(failure(&other), WebFailure::Unreachable(worded.clone()));
        }
    }
}
