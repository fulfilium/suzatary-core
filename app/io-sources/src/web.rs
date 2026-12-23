//! The page fetcher behind `suzatary_services::web::Web`: GET only, no cookies or
//! credentials, a timeout, a bounded body, over [`Ureq::public_only`], which refuses any name
//! resolving off the public internet, on every redirect as on the first address.

use std::sync::Arc;
use std::time::Duration;

use suzatary_services::web::{
    AllowRule, WebAnswer, WebError, WebFailure, WebRequest, WebUrl, allowed,
};

use suzatary_io_access::http::{Http, HttpError, Req, Resp, Ureq};

/// Bytes.
const MAX_BODY: u64 = 2 * 1024 * 1024;

/// The most text handed back to the model, in characters.
pub const MAX_TEXT: usize = 60_000;

/// Redirects followed for one request.
const MAX_HOPS: usize = 5;

/// What let a request go out, which every redirect it follows must satisfy too.
#[derive(Debug, Clone, Copy)]
pub enum Pass<'a> {
    /// The owner tapped this address.
    Tapped,
    /// These rules allow it without a tap.
    Allowed(&'a [AllowRule]),
}

impl Pass<'_> {
    /// Whether the redirect `from` one address `to` another is followed.
    fn follows(self, from: &WebUrl, to: &WebUrl) -> bool {
        from.same_site(to)
            && match self {
                Pass::Tapped => true,
                Pass::Allowed(rules) => allowed(rules, &WebRequest::Fetch { url: to.clone() }),
            }
    }
}

#[derive(Clone)]
pub struct Fetcher {
    http: Arc<dyn Http>,
    timeout: Duration,
}

impl Fetcher {
    #[must_use]
    pub fn new(timeout: Duration) -> Self {
        Self::over(Arc::new(Ureq::public_only()), timeout)
    }

    /// The fetcher over `http`, which must itself refuse a private address.
    #[must_use]
    pub fn over(http: Arc<dyn Http>, timeout: Duration) -> Self {
        Self { http, timeout }
    }

    /// The page at `url`, as text, following the redirects `pass` lets it follow.
    ///
    /// # Errors
    /// [`WebFailure`]: every answer that is not a page of text.
    pub fn page(&self, url: &WebUrl, pass: Pass<'_>) -> Result<WebAnswer, WebFailure> {
        let mut at = url.clone();
        for _ in 0..=MAX_HOPS {
            match self.get(&at)? {
                Got::Page(answer) => return Ok(answer),
                Got::Redirect(to) if pass.follows(&at, &to) => at = to,
                Got::Redirect(to) => return Err(WebFailure::Moved { to }),
            }
        }
        Err(WebFailure::Redirects(MAX_HOPS))
    }

    fn get(&self, url: &WebUrl) -> Result<Got, WebFailure> {
        let resp = self
            .http
            .send(
                Req::get(url.as_str())
                    .header("User-Agent", "Mozilla/5.0 (compatible; suzatary-secretary)")
                    .timeout(self.timeout)
                    .limit(MAX_BODY),
            )
            .map_err(|error| failure(&error))?;
        match (resp.status, resp.header("location")) {
            (200..=299, _) => text(&resp).map(|text| {
                Got::Page(WebAnswer {
                    url: url.as_str().to_owned(),
                    status: resp.status,
                    text,
                })
            }),
            (301 | 302 | 303 | 307 | 308, Some(location)) => {
                pointed(url, location).map(Got::Redirect)
            }
            (status, _) => Err(WebFailure::Status(status)),
        }
    }
}

enum Got {
    Page(WebAnswer),
    Redirect(WebUrl),
}

/// The address `location` names, read against the page that sent it.
fn pointed(from: &WebUrl, location: &str) -> Result<WebUrl, WebFailure> {
    url::Url::parse(from.as_str())
        .and_then(|base| base.join(location))
        .map_err(|failed| failed.to_string())
        .and_then(|to| {
            to.as_str()
                .parse()
                .map_err(|failed: WebError| failed.to_string())
        })
        .map_err(|failed| {
            WebFailure::Refused(format!(
                "it redirects to an address this box does not open: {failed}"
            ))
        })
}

fn text(resp: &Resp) -> Result<String, WebFailure> {
    let kind = resp
        .header("content-type")
        .filter(|kind| !kind.trim().is_empty())
        .unwrap_or("content of no named type")
        .to_ascii_lowercase();
    if kind.contains("html") {
        Ok(capped(&suzatary_io_mail::mailbox::text::html_to_text(
            &resp.text(),
        )))
    } else if kind.starts_with("text/") || kind.contains("json") || kind.contains("xml") {
        Ok(capped(&resp.text()))
    } else {
        Err(WebFailure::NotText(kind))
    }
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
    use suzatary_io_access::http::Scripted;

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

    fn url(text: &str) -> WebUrl {
        text.parse().expect("a public URL")
    }

    fn resp(status: u16, (name, value): (&str, &str)) -> Resp {
        Resp {
            status,
            headers: vec![(name.to_owned(), value.to_owned())],
            body: b"the page".to_vec(),
        }
    }

    /// One site: `www.example.org` sends to its home, the bare name to `www.`, `/away` to
    /// another site, `/in` to a private address, `/inside` to a name that resolves to one, and
    /// `/round` to itself.
    fn site(pass: Pass<'_>, from: &str) -> Result<String, WebFailure> {
        let http = Scripted::new(|req| {
            Ok(match req.url.as_str() {
                "https://example.org/" => resp(301, ("location", "https://www.example.org/")),
                "https://www.example.org/" => resp(302, ("location", "/home")),
                "https://www.example.org/home" => resp(200, ("content-type", "text/plain")),
                "https://www.example.org/away" => resp(302, ("location", "https://other.example/")),
                "https://www.example.org/in" => resp(302, ("location", "http://10.0.0.1/")),
                "https://www.example.org/inside" => {
                    resp(302, ("location", "https://example.org/rebound"))
                }
                "https://example.org/rebound" => {
                    return Err(HttpError::Private {
                        host: "example.org".to_owned(),
                        ip: std::net::IpAddr::from([10, 0, 0, 1]),
                    });
                }
                "https://www.example.org/round" => resp(302, ("location", "/round")),
                _ => resp(503, ("content-type", "text/html")),
            })
        });
        Fetcher::over(Arc::new(http), Duration::from_secs(1))
            .page(&url(from), pass)
            .map(|answer| answer.url)
    }

    /// The boundary: no redirect reaches a private address, another site, or, without a tap, a
    /// host no rule allows.
    #[test]
    fn a_redirect_is_followed_only_where_the_request_itself_could_go() {
        let home = Ok("https://www.example.org/home".to_owned());
        assert_eq!(site(Pass::Tapped, "https://example.org/"), home);
        assert_eq!(
            site(Pass::Tapped, "https://www.example.org/away"),
            Err(WebFailure::Moved {
                to: url("https://other.example/")
            })
        );
        for private in [
            "https://www.example.org/in",
            "https://www.example.org/inside",
        ] {
            assert!(
                matches!(site(Pass::Tapped, private), Err(WebFailure::Refused(_))),
                "{private}"
            );
        }
        assert_eq!(
            site(Pass::Tapped, "https://www.example.org/round"),
            Err(WebFailure::Redirects(MAX_HOPS))
        );
        assert_eq!(
            site(Pass::Tapped, "https://www.example.org/down"),
            Err(WebFailure::Status(503))
        );
        let bare: AllowRule = "example.org".parse().expect("a rule");
        let whole: AllowRule = "*.example.org".parse().expect("a rule");
        assert_eq!(site(Pass::Allowed(&[whole]), "https://example.org/"), home);
        assert_eq!(
            site(Pass::Allowed(&[bare]), "https://example.org/"),
            Err(WebFailure::Moved {
                to: url("https://www.example.org/")
            })
        );
    }
}
