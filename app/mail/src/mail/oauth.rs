//! What a device-code sign-in and a refusal are, sans I/O: the answers an endpoint gives, read once
//! into [`DeviceCode`], [`Polled`] and [`OauthError`]. A sign-in needs a [`Consent`], which nothing
//! unattended holds or can build.

use suzatary_base::capability::Secret;

/// Where Microsoft's Graph is; a test serves it on loopback.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoints {
    graph: String,
}

impl Endpoints {
    #[must_use]
    pub fn microsoft() -> Self {
        Self {
            graph: "https://graph.microsoft.com/v1.0".to_owned(),
        }
    }

    /// The same paths under `base`, a fake Microsoft a test serves.
    #[must_use]
    pub fn at(base: &str) -> Self {
        Self {
            graph: format!("{}/v1.0", base.trim_end_matches('/')),
        }
    }

    #[must_use]
    pub fn graph(&self) -> &str {
        &self.graph
    }
}

/// A claim that a human is watching, which the device-code flow requires.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Consent(());

impl Consent {
    /// Claim that an operator is at a terminal waiting to type a code.
    #[must_use]
    pub fn given_at_a_terminal() -> Self {
        Self(())
    }

    /// Claim that the owner tapped a proposal, witnessed by a [`suzatary_signatures::signatures::Tap`].
    #[must_use]
    pub fn given_by_tap(_tap: &suzatary_signatures::signatures::Tap) -> Self {
        Self(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormPost {
    pub url: String,
    /// `application/x-www-form-urlencoded` fields.
    pub form: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answered {
    pub status: u16,
    /// The body, parsed; a non-JSON body is [`OauthError::Unreadable`] before it gets here.
    pub body: serde_json::Value,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum OauthError {
    /// The endpoint answered a body that is not JSON or lacks the step's field.
    #[error("the {step} response could not be read: {why}")]
    Unreadable {
        /// Which step: "device code", "token".
        step: &'static str,
        why: String,
    },
    /// The endpoint said no, carried whole because operators search `AADSTS` codes.
    #[error("{code}: {description}")]
    Refused {
        code: String,
        /// Its `error_description`, or the body when it named none.
        description: String,
    },
    /// The organisation's administrator must approve the app before anyone in it signs in, so
    /// no new sign-in or retry mends it. Parsed once, where a refusal is read.
    #[error(
        "an administrator of the account's organisation must approve this app before it can \
         sign in ({code}: {description})"
    )]
    AdminApproval { code: String, description: String },
}

/// What a silent access answers: a token, or that a person must sign in, never a prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Silent<T> {
    Token(T),
    NeedsLogin(NeedsLogin),
}

impl<T> Silent<T> {
    pub fn required(self) -> Result<T, NeedsLogin> {
        match self {
            Self::Token(token) => Ok(token),
            Self::NeedsLogin(needs) => Err(needs),
        }
    }
}

/// Why a person has to sign in; the message names the verb to run.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NeedsLogin {
    #[error(
        "no {slot} authorisation for {email} — run `suzatary auth {email} --scope {slot}` at a terminal"
    )]
    NeverGranted { email: String, slot: &'static str },
    /// An administrator of the account's organisation must approve the app: a new sign-in does
    /// not mend it, so no re-authorisation is asked.
    #[error(
        "an administrator of the organisation of {email} must approve this app before its {slot} \
         authorisation works ({code}: {description})"
    )]
    AdminApproval {
        email: String,
        slot: &'static str,
        code: String,
        description: String,
    },
    #[error(
        "the Google sign-in for {email} is missing or has lapsed ({why}) — sign it in again from \
         its card in the Inbox; a Google client left in Testing ends each sign-in after 7 days, \
         so publish it to In production"
    )]
    Google { email: String, why: String },
}

/// An OAuth 2.0 `error` that only a person can answer: the provider ended the grant or the
/// client, and no retry mends it. The one list every puller reads a refusal against.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lapse {
    InvalidGrant,
    InvalidClient,
    UnauthorizedClient,
    /// The OAuth client was deleted at the provider.
    DeletedClient,
    InteractionRequired,
    ConsentRequired,
    LoginRequired,
}

impl Lapse {
    pub const ALL: [Lapse; 7] = [
        Lapse::InvalidGrant,
        Lapse::InvalidClient,
        Lapse::UnauthorizedClient,
        Lapse::DeletedClient,
        Lapse::InteractionRequired,
        Lapse::ConsentRequired,
        Lapse::LoginRequired,
    ];

    /// The `error` the provider sends.
    #[must_use]
    pub const fn code(self) -> &'static str {
        match self {
            Lapse::InvalidGrant => "invalid_grant",
            Lapse::InvalidClient => "invalid_client",
            Lapse::UnauthorizedClient => "unauthorized_client",
            Lapse::DeletedClient => "deleted_client",
            Lapse::InteractionRequired => "interaction_required",
            Lapse::ConsentRequired => "consent_required",
            Lapse::LoginRequired => "login_required",
        }
    }

    /// The lapse an `error` names; `None` for any other code, which is an outage or a fault of
    /// the request.
    #[must_use]
    pub fn of_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|lapse| lapse.code() == code)
    }

    /// The lapse the last `RefreshError` of a lieer run names. Python prints it as
    /// `RefreshError: ('<code>: <words>', {'error': '<code>', ...})`; this is the one place that
    /// reads that text.
    #[must_use]
    pub fn of_refresh_error(output: &str) -> Option<Self> {
        const KEY: &str = "'error': '";
        let line = output.lines().rfind(|line| line.contains("RefreshError"))?;
        let from = line.find(KEY)? + KEY.len();
        let code = line[from..].split('\'').next()?;
        Self::of_code(code)
    }
}

impl std::fmt::Display for Lapse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.code())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceCode {
    /// The opaque code this machine polls with. Never printed.
    pub device_code: Secret,
    pub user_code: String,
    pub verification_uri: String,
    /// Microsoft's own sentence, printed verbatim.
    pub message: String,
    /// Seconds to wait between polls, as the endpoint asked.
    pub interval_seconds: u64,
    pub expires_in_seconds: u64,
}

pub fn read_device_code(answered: &Answered) -> Result<DeviceCode, OauthError> {
    if let Some(refused) = refusal(answered) {
        return Err(refused);
    }
    let field = |name: &'static str| -> Result<String, OauthError> {
        answered
            .body
            .get(name)
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| OauthError::Unreadable {
                step: "device code",
                why: format!("no {name}"),
            })
    };
    let seconds = |name: &str, fallback: u64| -> u64 {
        answered
            .body
            .get(name)
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(fallback)
    };
    let user_code = field("user_code")?;
    let verification_uri = field("verification_uri")?;
    Ok(DeviceCode {
        device_code: Secret::new(field("device_code")?),
        message: answered
            .body
            .get("message")
            .and_then(serde_json::Value::as_str)
            .map_or_else(
                || {
                    format!(
                        "To sign in, open {verification_uri} and enter the code {user_code} to authenticate."
                    )
                },
                str::to_owned,
            ),
        user_code,
        verification_uri,
        interval_seconds: seconds("interval", 5),
        expires_in_seconds: seconds("expires_in", 900),
    })
}

/// Polls with `ask`, sleeping with `wait`, until `read` gives a grant, an error, or the code expires
/// (`expired_token`).
///
/// # Errors
/// The first error of `ask` or `read`, or the expiry.
pub fn poll_until<T>(
    code: &DeviceCode,
    who: &str,
    wait: &dyn Fn(std::time::Duration),
    mut ask: impl FnMut() -> Result<Answered, OauthError>,
    read: impl Fn(&Answered, u64) -> Result<Polled<T>, OauthError>,
) -> Result<T, OauthError> {
    let mut interval = code.interval_seconds;
    let mut elapsed = 0u64;
    loop {
        match read(&ask()?, interval)? {
            Polled::Granted(grant) => return Ok(grant),
            Polled::Pending { wait_seconds } => {
                interval = wait_seconds;
                elapsed += wait_seconds;
                if elapsed > code.expires_in_seconds {
                    return Err(OauthError::Refused {
                        code: "expired_token".to_owned(),
                        description: format!(
                            "the device code for {who} expired before it was used"
                        ),
                    });
                }
                wait(std::time::Duration::from_secs(wait_seconds));
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Polled<G> {
    /// Nobody has typed the code yet; wait this many seconds and poll again.
    Pending { wait_seconds: u64 },
    /// Done: the grant.
    Granted(G),
}

/// Seconds to wait before the next poll, or `None` when the answer is no wait.
///
/// # Errors
/// The endpoint's refusal.
pub fn pending(answered: &Answered, interval_seconds: u64) -> Result<Option<u64>, OauthError> {
    let Some(code) = error_code(answered) else {
        return Ok(None);
    };
    match code.as_str() {
        "authorization_pending" => Ok(Some(interval_seconds)),
        // The endpoint's guidance is to add five seconds each time.
        "slow_down" => Ok(Some(interval_seconds + 5)),
        _ => Err(refusal(answered).unwrap_or(OauthError::Unreadable {
            step: "token",
            why: code,
        })),
    }
}

fn error_code(answered: &Answered) -> Option<String> {
    answered
        .body
        .get("error")
        .and_then(serde_json::Value::as_str)
        .map(str::to_owned)
}

/// The `AADSTS` codes that say an administrator must approve the app: consent not given by the
/// user or an administrator, an administrator required to consent, and an application that needs
/// an administrator's approval.
const ADMIN_APPROVAL: [u32; 3] = [65001, 90094, 90095];

/// Microsoft's words, which the box shows but does not trust: control characters removed and at
/// most [`MAX_WORDS`] characters kept.
fn outside_words(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .take(MAX_WORDS)
        .collect()
}

const MAX_WORDS: usize = 300;

/// The `AADSTS` code an answer names: the first of its `error_codes`, else the number its
/// description opens with (`AADSTS65001: …`).
fn aadsts(answered: &Answered) -> Option<u32> {
    answered
        .body
        .get("error_codes")
        .and_then(serde_json::Value::as_array)
        .and_then(|codes| codes.first())
        .and_then(serde_json::Value::as_u64)
        .and_then(|code| u32::try_from(code).ok())
        .or_else(|| {
            let description = answered.body.get("error_description")?.as_str()?;
            let digits = description.strip_prefix("AADSTS")?;
            let end = digits
                .find(|c: char| !c.is_ascii_digit())
                .unwrap_or(digits.len());
            digits[..end].parse().ok()
        })
}

/// The refusal this answer is; a non-2xx with no `error` field is one, named by its status. The
/// one place a refusal is read for the class an administrator alone mends.
pub fn refusal(answered: &Answered) -> Option<OauthError> {
    match error_code(answered) {
        Some(code) => {
            let description = answered
                .body
                .get("error_description")
                .and_then(serde_json::Value::as_str)
                .map_or_else(|| answered.body.to_string(), str::to_owned);
            Some(
                if aadsts(answered).is_some_and(|n| ADMIN_APPROVAL.contains(&n)) {
                    OauthError::AdminApproval {
                        code,
                        description: outside_words(&description),
                    }
                } else {
                    OauthError::Refused { code, description }
                },
            )
        }
        None if !(200..300).contains(&answered.status) => Some(OauthError::Refused {
            code: format!("HTTP {}", answered.status),
            description: answered.body.to_string(),
        }),
        None => None,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn answered(status: u16, body: serde_json::Value) -> Answered {
        Answered { status, body }
    }

    #[test]
    fn a_refusal_that_needs_an_administrator_is_its_own_class() {
        for (code, error_codes) in [
            ("AADSTS65001", json!([65001])),
            ("AADSTS90094", json!([90094])),
            ("AADSTS90095", json!(null)),
        ] {
            let body = json!({
                "error": "consent_required",
                "error_description": format!("{code}: Need admin approval"),
                "error_codes": error_codes,
            });
            let refused = answered(400, body);
            assert!(
                matches!(pending(&refused, 5), Err(OauthError::AdminApproval { .. })),
                "{code}"
            );
            assert!(matches!(
                read_device_code(&refused),
                Err(OauthError::AdminApproval { .. })
            ));
        }
        let other = answered(
            400,
            json!({"error": "invalid_grant", "error_description": "AADSTS70008: expired"}),
        );
        assert!(matches!(
            pending(&other, 5),
            Err(OauthError::Refused { .. })
        ));
    }

    #[test]
    fn a_device_code_answer_carries_the_operators_own_words() {
        let code = read_device_code(&answered(
            200,
            serde_json::json!({
                "device_code": "dc-1",
                "user_code": "ABCD-EFGH",
                "verification_uri": "https://microsoft.com/devicelogin",
                "message": "To sign in, use a web browser to open …",
                "interval": 7,
                "expires_in": 600,
            }),
        ))
        .expect("a device code");
        assert_eq!(code.user_code, "ABCD-EFGH");
        assert_eq!(code.verification_uri, "https://microsoft.com/devicelogin");
        assert!(code.message.starts_with("To sign in"));
        assert_eq!(code.interval_seconds, 7);
        assert_eq!(code.expires_in_seconds, 600);
        assert!(!format!("{code:?}").contains("dc-1"));
    }
}
