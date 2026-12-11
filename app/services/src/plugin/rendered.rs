//! A request a sink rendered, and the one door to a [`Sendable`].

use suzatary_health::health::plugin::{MAX_BODY, Refusal};

use super::fetch::{admitted_grant, admitted_url};
use super::{Allowed, Headers, Sendable};

/// How a sink's request is sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verb {
    Post,
    Put,
}

/// What a sink asked for, untrusted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rendered {
    pub verb: Verb,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub grant: Option<String>,
}

impl Rendered {
    /// Check this request against `allowed`: a declared URL and headers, a body under
    /// [`MAX_BODY`], and a named grant that sends there.
    ///
    /// # Errors
    /// The [`Refusal`] of the first check that fails.
    pub fn admit(self, allowed: &Allowed) -> Result<Sendable, Refusal> {
        let headers = Headers::admit(allowed, self.headers)?;
        let url = admitted_url(allowed, self.url)?;
        if self.body.len() > MAX_BODY {
            return Err(Refusal::BodyTooLarge);
        }
        let grant = self
            .grant
            .map(|name| admitted_grant(allowed, &url, name, Refusal::GrantNotForSending))
            .transpose()?;
        Ok(Sendable {
            verb: self.verb,
            url,
            headers,
            body: self.body,
            grant,
        })
    }
}

#[cfg(test)]
mod tests {
    use suzatary_grant::Flow;
    use suzatary_health::health::plugin::MAX_BODY;

    use super::*;
    use crate::plugin::Places;

    fn allowed() -> Allowed {
        let paths = |paths: &[&str]| {
            paths
                .iter()
                .map(|path| (*path).to_owned())
                .collect::<Vec<_>>()
        };
        let service = |prefix: &str| {
            Places::parse(
                "G",
                None,
                Some("https://push.example.test"),
                &paths(&[prefix]),
            )
            .expect("places")
        };
        let device = Flow::DeviceCode(suzatary_grant::DeviceCode::replayed());
        Allowed::new("push", &[])
            .and_then(|allowed| {
                allowed.with_reach("https://push.example.test", Some(&paths(&["/v1/", "/x/"])))
            })
            .and_then(|allowed| allowed.with_header("Title"))
            .and_then(|allowed| {
                allowed.with_grant(
                    "PLUGIN_PUSH_SEND",
                    device.clone(),
                    &paths(&["send"]),
                    &[],
                    service("/v1/"),
                )
            })
            .and_then(|allowed| {
                allowed.with_grant(
                    "PLUGIN_PUSH_READ",
                    device,
                    &paths(&["read"]),
                    &[],
                    service("/v1/"),
                )
            })
            .expect("a manifest")
    }

    fn rendered(url: &str, grant: Option<&str>, body: usize) -> Rendered {
        Rendered {
            verb: Verb::Post,
            url: url.to_owned(),
            headers: vec![("Title".to_owned(), "Suzatary".to_owned())],
            body: vec![b'x'; body],
            grant: grant.map(str::to_owned),
        }
    }

    /// Security boundary: a sink's request leaves only for a declared place, with a grant that
    /// sends there and under the cap. Each way past one is refused by name, and the one request
    /// that keeps within them is admitted with the grant that signs it.
    #[test]
    fn a_rendered_request_is_admitted_only_within_the_manifest() {
        let allowed = allowed();
        let url = "https://push.example.test/v1/send";
        let admitted = rendered(url, Some("PLUGIN_PUSH_SEND"), 10)
            .admit(&allowed)
            .expect("within the manifest");
        assert_eq!(
            admitted.grant().map(|grant| grant.name().as_str()),
            Some("PLUGIN_PUSH_SEND")
        );
        assert!(
            rendered(url, None, 0).admit(&allowed).is_ok(),
            "no grant is a request signed by nothing"
        );
        let refuses = |request: Rendered| request.admit(&allowed).expect_err("refused").to_string();
        for (request, said) in [
            (
                rendered("https://push.example.test/other", None, 0),
                "reached only under declared paths",
            ),
            (
                rendered("https://elsewhere.example.test/v1/", None, 0),
                "is not an origin this plugin may reach",
            ),
            (
                rendered(url, Some("PLUGIN_PUSH_READ"), 0),
                "PLUGIN_PUSH_READ is not granted to send",
            ),
            (
                rendered(
                    "https://push.example.test/x/send",
                    Some("PLUGIN_PUSH_SEND"),
                    0,
                ),
                "PLUGIN_PUSH_SEND does not reach",
            ),
            (
                rendered(url, Some("PLUGIN_PUSH_OTHER"), 0),
                "not a grant this plugin declares",
            ),
            (rendered(url, None, MAX_BODY + 1), "a request body is past"),
            (
                Rendered {
                    headers: vec![("Cookie".to_owned(), "a=b".to_owned())],
                    ..rendered(url, None, 0)
                },
                "not a header this plugin declares",
            ),
        ] {
            let refusal = refuses(request);
            assert!(refusal.contains(said), "{refusal}");
        }
    }
}
