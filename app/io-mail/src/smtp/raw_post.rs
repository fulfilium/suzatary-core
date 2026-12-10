//! The host's send over a declared [`RawPost`]: the message, encoded, as one field of a JSON body
//! posted to the declared url with a bearer.

use std::collections::BTreeMap;
use std::time::Duration;

use base64::Engine as _;
use suzatary_base::capability::Secret;
use suzatary_io_access::http::{Http, HttpError, Req};
use suzatary_mail::mail::send::{SendError, Step};
use suzatary_plugin::submission::{Encoding, RawPost};

const TIMEOUT: Duration = Duration::from_mins(1);

/// Characters of an error body kept, so a whole HTML page never lands in a refusal.
const ERROR_CAP: usize = 300;

/// Post `mime` and return the bytes of the encoded body field.
///
/// A POST that never left, or a 4xx, did not send; one lost after leaving, or a 5xx, may have.
///
/// # Errors
/// `Transport` at `Connect` (the POST never left) or at `Message` (a 4xx); `Unanswered` for a POST
/// lost on the way or a 5xx.
pub(super) fn submit(
    post: &RawPost,
    http: &dyn Http,
    token: &Secret,
    mime: &[u8],
) -> Result<usize, SendError> {
    let encoded = match post.encoding() {
        // Padded, because Gmail's API documents only the padded url-safe form.
        Encoding::Base64url => base64::engine::general_purpose::URL_SAFE.encode(mime),
    };
    let body = BTreeMap::from([(post.field(), encoded.as_str())]);
    let resp = http
        .send(
            Req::json(post.url().to_string(), &body)
                .bearer(token)
                .timeout(TIMEOUT),
        )
        .map_err(|error| match error {
            HttpError::NotSent(why) => SendError::Transport {
                step: Step::Connect,
                why,
            },
            private @ HttpError::Private { .. } => SendError::Transport {
                step: Step::Connect,
                why: private.to_string(),
            },
            HttpError::TimedOut(why) | HttpError::Lost(why) => SendError::Unanswered(why),
        })?;
    if !resp.ok() {
        let why = format!(
            "HTTP {}: {}",
            resp.status,
            suzatary_base::spelling::shorten(&resp.text(), ERROR_CAP)
        );
        return Err(if resp.status < 500 {
            SendError::Transport {
                step: Step::Message,
                why,
            }
        } else {
            SendError::Unanswered(why)
        });
    }
    Ok(encoded.len())
}

#[cfg(test)]
mod tests {
    use suzatary_io_access::http::{Resp, Scripted};
    use suzatary_plugin::submission::Submission;

    use super::*;

    /// A send that may have gone must not read as one that did not: a POST that never left or a
    /// 4xx did not send, and one lost after leaving or a 5xx may have.
    #[test]
    fn a_post_that_may_have_gone_is_told_apart_from_one_that_did_not() {
        let Submission::RawPost(post) = crate::smtp::gmail_raw_post() else {
            panic!("the gmail submission is a raw post");
        };
        let token = Secret::new("token");
        let sent = |answer| submit(&post, &Scripted::always(answer), &token, b"mime");
        let transport = |step| move |got: Result<usize, SendError>| matches!(got, Err(SendError::Transport { step: s, .. }) if s == step);
        assert!(transport(Step::Connect)(sent(Err(HttpError::NotSent(
            "down".into()
        )))));
        assert!(transport(Step::Message)(sent(Ok(Resp::new(403, "no")))));
        for lost in [
            HttpError::TimedOut("slow".into()),
            HttpError::Lost("cut".into()),
        ] {
            assert!(matches!(sent(Err(lost)), Err(SendError::Unanswered(_))));
        }
        assert!(matches!(
            sent(Ok(Resp::new(503, "busy"))),
            Err(SendError::Unanswered(_))
        ));
        assert_eq!(sent(Ok(Resp::new(200, "{}"))), Ok("bWltZQ==".len()));

        let http = Scripted::always(Ok(Resp::new(200, "{}")));
        submit(&post, &http, &token, b"mime").expect("sent");
        let request = &http.sent()[0];
        assert!(request.url.ends_with("/gmail/v1/users/me/messages/send"));
        assert_eq!(request.body, br#"{"raw":"bWltZQ=="}"#);
    }
}
