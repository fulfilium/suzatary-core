//! The fence a plugin's request crosses: its request as the plugin wrote it, and what the host may
//! send for it.

use suzatary_base::capability::Secret;

use super::{Admitted, Allowed, Headers, Place, Reads, Unadmitted, Use};
use suzatary_health::health::plugin::{CredentialName, PluginUrl, Refusal, Said};

/// The most bytes of an answer's body the host reads.
pub const MAX_RESPONSE: u64 = 8 * 1024 * 1024;

/// Where a plugin asked a request to go: untrusted, unparsed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// A URL the plugin wrote.
    Url(String),
    /// A credential whose value is the URL, by name.
    Credential(String),
    /// A URL the plugin wrote, to go with the token of a grant it names.
    Granted { url: String, grant: String },
}

/// What a plugin asked for: untrusted, and only ever turned into an [`Outgoing`] by
/// [`Request::admit`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub target: Target,
    /// Header names and values as the plugin wrote them.
    pub headers: Vec<(String, String)>,
}

/// A request [`Request::admit`] let through. It may hold a credential's value, so its `Debug`
/// prints the origin only, and its answer reaches the plugin only through [`Outgoing::answer`].
#[derive(Debug)]
pub struct Outgoing {
    url: PluginUrl,
    headers: Headers,
    auth: Auth,
}

/// What a request is sent with beyond its headers.
#[derive(Debug)]
enum Auth {
    Open,
    /// The URL is this credential's value.
    Link(CredentialName, Secret),
    /// The request carries the token of this grant, which the performer signs in for.
    Grant(Box<Admitted<Reads>>),
}

impl Request {
    /// Check this request against `allowed`, reading a credential's value through `resolve`.
    ///
    /// A name `allowed` does not declare is refused before `resolve` is asked anything, so it
    /// never reaches the secret store; a value goes only into the [`Outgoing`]. A store that
    /// could not answer is [`Refusal::CredentialUnavailable`], never "unset". A grant's own value
    /// is not read here: the performer reads it, once the grant admits the request.
    pub fn admit<E>(
        self,
        allowed: &Allowed,
        resolve: impl FnOnce(&CredentialName) -> Result<Option<Secret>, E>,
    ) -> Result<Outgoing, Refusal> {
        let headers = Headers::admit(allowed, self.headers)?;
        let (url, auth) = match self.target {
            Target::Url(text) => (admitted_url(allowed, text)?, Auth::Open),
            Target::Credential(name) => {
                let declared = allowed
                    .declared(&name)
                    .ok_or_else(|| Refusal::CredentialNotDeclared(Said::clip(name)))?
                    .clone();
                let value = resolve(&declared)
                    .map_err(|_| Refusal::CredentialUnavailable(declared.clone()))?
                    .filter(|value| !value.expose().is_empty())
                    .ok_or_else(|| Refusal::CredentialUnset(declared.clone()))?;
                let url = PluginUrl::parse(value.expose())
                    .ok_or_else(|| Refusal::CredentialNotAUrl(declared.clone()))?;
                if !url.origin().is_confidential() {
                    return Err(Refusal::InTheClear(declared));
                }
                allowed.admit(&url)?;
                (url, Auth::Link(declared, value))
            }
            Target::Granted { url, grant } => {
                let url = admitted_url(allowed, url)?;
                let admitted =
                    admitted_grant::<Reads>(allowed, &url, grant, Refusal::GrantNotForReading)?;
                (url, Auth::Grant(Box::new(admitted)))
            }
        };
        Ok(Outgoing { url, headers, auth })
    }
}

fn parse(text: String) -> Result<PluginUrl, Refusal> {
    PluginUrl::parse(&text).ok_or_else(|| Refusal::BadUrl(Said::clip(text)))
}

/// The URL `text` spells, when `allowed` reaches it.
pub(super) fn admitted_url(allowed: &Allowed, text: String) -> Result<PluginUrl, Refusal> {
    let url = parse(text)?;
    allowed.admit(&url)?;
    Ok(url)
}

/// The grant `name` of `allowed`, admitted for the use `U` at `url`. `not_for` is the refusal
/// for a grant whose purpose leaves `U` out.
pub(super) fn admitted_grant<U: Use>(
    allowed: &Allowed,
    url: &PluginUrl,
    name: String,
    not_for: fn(CredentialName) -> Refusal,
) -> Result<Admitted<U>, Refusal> {
    let declared = allowed
        .granted(&name)
        .ok_or_else(|| Refusal::GrantNotDeclared(Said::clip(name)))?;
    declared
        .admit::<U>(Place::Url(url))
        .map_err(|unadmitted| match unadmitted {
            Unadmitted::Purpose { grant, .. } => not_for(grant),
            Unadmitted::Place { grant, .. } => Refusal::GrantNotReaching(grant),
        })
}

impl Outgoing {
    /// The URL to send, as reprinted from what was checked.
    #[must_use]
    pub fn url(&self) -> &PluginUrl {
        &self.url
    }

    /// The headers to send, each one the plugin's manifest declares.
    #[must_use]
    pub fn headers(&self) -> &Headers {
        &self.headers
    }

    /// The grant whose token goes with the request, which admits reading this URL.
    #[must_use]
    pub fn grant(&self) -> Option<&Admitted<Reads>> {
        match &self.auth {
            Auth::Grant(admitted) => Some(admitted),
            Auth::Open | Auth::Link(..) => None,
        }
    }

    /// The answer's body as the plugin may see it: withheld whole if it carries the credential's
    /// value, or the path or the query of the URL that value is, since each is the secret, or the
    /// `bearer` token the request was sent with. Refused, never edited.
    pub fn answer(&self, body: Vec<u8>, bearer: Option<&Secret>) -> Result<Vec<u8>, Refusal> {
        let (name, secrets) = match (&self.auth, bearer) {
            (Auth::Link(name, value), _) => {
                let rest = self.url.rest();
                let (path, query) = rest.split_once('?').unwrap_or((rest, ""));
                let path = Some(path).filter(|path| path.len() > 1);
                let query = Some(query).filter(|query| !query.is_empty());
                (name, vec![Some(value.expose()), path, query])
            }
            (Auth::Grant(admitted), Some(token)) => (admitted.name(), vec![Some(token.expose())]),
            (Auth::Grant(_) | Auth::Open, _) => return Ok(body),
        };
        let carried = |part: &str| body.windows(part.len()).any(|at| at == part.as_bytes());
        if secrets.into_iter().flatten().any(carried) {
            Err(Refusal::Echoed(name.clone()))
        } else {
            Ok(body)
        }
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use proptest::prelude::*;

    use super::*;
    use crate::plugin::Places;
    use suzatary_grant::Flow;
    use suzatary_health::health::plugin::{HeaderName, Origin};

    fn manifest() -> Allowed {
        let origins = [
            "http://127.0.0.1:9000",
            "https://calendar.example",
            "http://calendar.example",
        ];
        let paths = |paths: &[&str]| {
            paths
                .iter()
                .map(|path| (*path).to_owned())
                .collect::<Vec<_>>()
        };
        let api = |prefixes: &[&str]| {
            Places::parse("G", None, Some("https://api.example"), &paths(prefixes)).expect("places")
        };
        let mut allowed = Allowed::new("fence", &origins)
            .and_then(|allowed| {
                allowed.with_reach(
                    "https://api.example",
                    Some(&paths(&["/calendar/v3/", "/gmail/v1/"])),
                )
            })
            .and_then(|allowed| allowed.with_header("Accept"))
            .and_then(|allowed| allowed.with_header("If-None-Match"))
            .and_then(|allowed| {
                allowed.with_grant(
                    "PLUGIN_FENCE_API",
                    Flow::DeviceCode(suzatary_grant::DeviceCode::replayed()),
                    &paths(&["read"]),
                    &[],
                    api(&["/calendar/v3/"]),
                )
            })
            .and_then(|allowed| {
                allowed.with_grant(
                    "PLUGIN_FENCE_OUT",
                    Flow::Password,
                    &paths(&["send"]),
                    &[],
                    api(&["/calendar/v3/"]),
                )
            })
            .expect("the fixture manifest");
        for credential in [
            "PLUGIN_FENCE_ICS",
            "PLUGIN_FENCE_UNSET",
            "PLUGIN_FENCE_ELSEWHERE",
            "PLUGIN_FENCE_PLAIN",
        ] {
            allowed = allowed.with_link(credential).expect("a credential");
        }
        allowed
    }

    fn value(name: &str) -> Option<&'static str> {
        match name {
            "PLUGIN_FENCE_ICS" => Some("https://calendar.example/private-s3cret/basic.ics"),
            "PLUGIN_FENCE_ELSEWHERE" => Some("https://evil.example/private-s3cret"),
            "PLUGIN_FENCE_PLAIN" => Some("http://calendar.example/private-s3cret"),
            "MODEL_TOKEN" => Some("the-app-s-own-key"),
            _ => None,
        }
    }

    fn request(target: Target, headers: &[(&str, &str)]) -> Request {
        Request {
            target,
            headers: headers
                .iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                .collect(),
        }
    }

    /// The secret store, recording every name it was asked for.
    fn admit(target: Target, asked: &RefCell<Vec<String>>) -> Result<Outgoing, Refusal> {
        request(target, &[]).admit(&manifest(), |name| {
            asked.borrow_mut().push(name.to_string());
            Ok::<_, ()>(value(name.as_str()).map(Secret::new))
        })
    }

    fn admitted(request: Request) -> Result<Outgoing, Refusal> {
        request.admit(&manifest(), |_| Ok::<_, ()>(None))
    }

    fn named(name: &str) -> CredentialName {
        manifest().declared(name).expect("declared").clone()
    }

    fn granted(url: &str, grant: &str) -> Target {
        Target::Granted {
            url: url.to_owned(),
            grant: grant.to_owned(),
        }
    }

    fn origin(text: &str) -> Origin {
        Origin::parse(text).expect("an origin")
    }

    /// Each target reaches only an allowed origin, a secret URL only over TLS or loopback, and a
    /// name the manifest does not declare never reaches the secret store.
    #[test]
    fn each_target_is_admitted_or_refused_by_name() {
        let url = |text: &str| Target::Url(text.to_owned());
        let credential = |name: &str| Target::Credential(name.to_owned());
        let evil = || Refusal::OriginNotAllowed(origin("https://evil.example"));
        for (target, admitted, asked) in [
            (
                url("http://127.0.0.1:9000?since=1"),
                Ok("http://127.0.0.1:9000/?since=1"),
                vec![],
            ),
            (url("https://evil.example/"), Err(evil()), vec![]),
            (
                url("https://calendar.example@evil.example/"),
                Err(Refusal::BadUrl(Said::clip(
                    "https://calendar.example@evil.example/",
                ))),
                vec![],
            ),
            (
                credential("PLUGIN_FENCE_ICS"),
                Ok("https://calendar.example/private-s3cret/basic.ics"),
                vec!["PLUGIN_FENCE_ICS"],
            ),
            (
                credential("MODEL_TOKEN"),
                Err(Refusal::CredentialNotDeclared(Said::clip("MODEL_TOKEN"))),
                vec![],
            ),
            (
                credential("PLUGIN_FENCE_UNSET"),
                Err(Refusal::CredentialUnset(named("PLUGIN_FENCE_UNSET"))),
                vec!["PLUGIN_FENCE_UNSET"],
            ),
            (
                credential("PLUGIN_FENCE_ELSEWHERE"),
                Err(evil()),
                vec!["PLUGIN_FENCE_ELSEWHERE"],
            ),
            (
                credential("PLUGIN_FENCE_PLAIN"),
                Err(Refusal::InTheClear(named("PLUGIN_FENCE_PLAIN"))),
                vec!["PLUGIN_FENCE_PLAIN"],
            ),
        ] {
            let asked_for = RefCell::new(Vec::new());
            let shown = format!("{target:?}");
            let sent = admit(target, &asked_for);
            assert_eq!(
                sent.as_ref()
                    .map(|sent| sent.url().to_string())
                    .map_err(Clone::clone),
                admitted.map(str::to_owned),
                "{shown}"
            );
            assert_eq!(asked_for.into_inner(), asked, "{shown}");
            if let Ok(sent) = sent {
                assert!(!format!("{sent:?}").contains("s3cret"), "{sent:?}");
            }
        }
    }

    /// A store that cannot answer is never read as an unset credential, and an answer carrying
    /// the credential's value is withheld whole.
    #[test]
    fn a_locked_store_is_unavailable_and_an_echo_is_withheld() {
        assert_eq!(
            request(Target::Credential("PLUGIN_FENCE_ICS".to_owned()), &[])
                .admit(&manifest(), |_| Err::<Option<Secret>, _>("locked"))
                .map(|_| ()),
            Err(Refusal::CredentialUnavailable(named("PLUGIN_FENCE_ICS")))
        );
        let sent = admit(
            Target::Credential("PLUGIN_FENCE_ICS".to_owned()),
            &RefCell::default(),
        )
        .expect("admitted");
        for echoed in [
            "see https://calendar.example/private-s3cret/basic.ics",
            "you asked for /private-s3cret/basic.ics",
        ] {
            assert_eq!(
                sent.answer(echoed.as_bytes().to_vec(), None),
                Err(Refusal::Echoed(named("PLUGIN_FENCE_ICS"))),
                "{echoed}"
            );
        }
        assert_eq!(
            sent.answer(b"BEGIN:VCALENDAR".to_vec(), None),
            Ok(b"BEGIN:VCALENDAR".to_vec())
        );
    }

    /// Security boundary: a plugin that declares prefixes of an origin reaches nothing else of it,
    /// by a URL, a link or a grant, and a path that a server could resolve out of a prefix is no
    /// path under it.
    #[test]
    fn a_request_outside_the_declared_prefixes_is_refused() {
        let api = origin("https://api.example");
        let escaped = [
            "https://api.example/storage/v1/b/theirs/o/data",
            "https://api.example/calendar/v30/events",
            "https://api.example/calendar/v3/../../storage/v1/",
            "https://api.example/calendar/v3/%2e%2E/storage/",
        ];
        for url in escaped {
            for target in [
                Target::Url(url.to_owned()),
                granted(url, "PLUGIN_FENCE_API"),
            ] {
                let shown = format!("{target:?}");
                assert_eq!(
                    admitted(request(target, &[])).map(|_| ()),
                    Err(Refusal::PathNotAllowed(api.clone())),
                    "{shown}"
                );
            }
        }
        for url in [
            "https://api.example/calendar/v3/calendars/primary/events?maxResults=5",
            "https://api.example/gmail/v1/users/me/messages",
        ] {
            assert!(
                admitted(request(Target::Url(url.to_owned()), &[])).is_ok(),
                "{url}"
            );
        }
    }

    /// Security boundary: a grant a manifest does not declare, one whose purpose is not reading,
    /// and one that does not reach the URL each refuse before any token is asked for.
    #[test]
    fn an_undeclared_or_unfit_grant_is_refused() {
        let events = "https://api.example/calendar/v3/events";
        let mail = "https://api.example/gmail/v1/users/me/messages";
        let reading = |grant: &str| admitted(request(granted(events, grant), &[]));
        assert!(reading("PLUGIN_FENCE_API").is_ok());
        assert_eq!(
            reading("PLUGIN_OTHER_API").map(|_| ()),
            Err(Refusal::GrantNotDeclared(Said::clip("PLUGIN_OTHER_API")))
        );
        assert_eq!(
            reading("PLUGIN_FENCE_ICS").map(|_| ()),
            Err(Refusal::GrantNotDeclared(Said::clip("PLUGIN_FENCE_ICS")))
        );
        assert_eq!(
            reading("PLUGIN_FENCE_OUT").map(|_| ()),
            Err(Refusal::GrantNotForReading(named_grant("PLUGIN_FENCE_OUT")))
        );
        assert_eq!(
            admitted(request(granted(mail, "PLUGIN_FENCE_API"), &[])).map(|_| ()),
            Err(Refusal::GrantNotReaching(named_grant("PLUGIN_FENCE_API")))
        );
    }

    fn named_grant(name: &str) -> CredentialName {
        manifest().granted(name).expect("declared").name().clone()
    }

    /// Security boundary: a header the manifest did not declare is refused whatever its case,
    /// `Authorization` and the headers that frame a message can never be declared, and a header
    /// is one printable line sent once.
    #[test]
    fn a_header_the_manifest_did_not_declare_is_refused() {
        let url = || Target::Url("https://calendar.example/feed.ics".to_owned());
        let with = |headers: &[(&str, &str)]| {
            admitted(request(url(), headers)).map(|sent| sent.headers().clone())
        };
        let accept = HeaderName::parse("accept").expect("a name");
        assert_eq!(
            with(&[("ACCEPT", "text/calendar"), ("if-none-match", "\"x\"")]).map(|headers| headers
                .iter()
                .map(|(n, v)| format!("{n}: {v}"))
                .collect::<Vec<_>>()),
            Ok(vec![
                "accept: text/calendar".to_owned(),
                "if-none-match: \"x\"".to_owned()
            ])
        );
        for undeclared in [
            "Authorization",
            "Cookie",
            "Host",
            "Proxy-Authorization",
            "Transfer-Encoding",
            "X-Anything",
            "Accept\r\nHost",
            "",
        ] {
            assert_eq!(
                with(&[(undeclared, "x")]),
                Err(Refusal::HeaderNotDeclared(Said::clip(undeclared))),
                "{undeclared:?}"
            );
        }
        assert_eq!(
            with(&[("Accept", "a"), ("accept", "b")]),
            Err(Refusal::HeaderTwice(accept.clone()))
        );
        for value in ["a\r\nHost: evil.example", "caf\u{e9}", &"x".repeat(1025)] {
            assert_eq!(
                with(&[("Accept", value)]),
                Err(Refusal::BadHeaderValue(accept.clone())),
                "{value:?}"
            );
        }
    }

    /// Security boundary: an answer carrying the token a grant was signed in with is withheld
    /// whole, as one carrying a link's value is.
    #[test]
    fn an_answer_that_echoes_the_bearer_token_is_withheld() {
        let sent = admitted(request(
            granted("https://api.example/calendar/v3/events", "PLUGIN_FENCE_API"),
            &[],
        ))
        .expect("admitted");
        assert_eq!(
            sent.grant().map(|grant| grant.name().as_str()),
            Some("PLUGIN_FENCE_API")
        );
        let token = Secret::new("ya29.the-token");
        assert_eq!(
            sent.answer(b"you sent ya29.the-token".to_vec(), Some(&token)),
            Err(Refusal::Echoed(named_grant("PLUGIN_FENCE_API")))
        );
        assert_eq!(
            sent.answer(b"{\"items\":[]}".to_vec(), Some(&token)),
            Ok(b"{\"items\":[]}".to_vec())
        );
    }

    proptest! {
        /// The fence's law: a name the manifest does not declare is refused by name, whatever
        /// it is, and the secret store is never asked.
        #[test]
        fn an_undeclared_name_never_reaches_the_secret_store(name in "(PLUGIN_FENCE_|APP_|)[A-Z_]{0,12}") {
            prop_assume!(manifest().declared(&name).is_none());
            let asked = RefCell::new(Vec::new());
            prop_assert_eq!(
                admit(Target::Credential(name.clone()), &asked).map(|_| ()),
                Err(Refusal::CredentialNotDeclared(Said::clip(name)))
            );
            prop_assert!(asked.into_inner().is_empty());
        }
    }
}
