//! Where Google's sign-in and its Calendar and Gmail APIs are.

use suzatary_services::plugin::AuthCode;

/// Google's endpoints: the authorization-code flow, which carries the authorize and token
/// endpoints, and the bases of the two APIs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Endpoints {
    flow: AuthCode,
    calendar: String,
    mail: String,
}

impl Endpoints {
    #[must_use]
    pub fn google() -> Self {
        Self {
            flow: super::auth_code().clone(),
            calendar: "https://www.googleapis.com/calendar/v3".to_owned(),
            mail: "https://gmail.googleapis.com/gmail/v1".to_owned(),
        }
    }

    /// The same paths under `base`, a fake Google a test serves.
    #[must_use]
    pub fn at(base: &str) -> Self {
        let base = base.trim_end_matches('/');
        Self {
            flow: super::auth_code()
                .with_endpoints(
                    &format!("{base}/o/oauth2/v2/auth"),
                    &format!("{base}/token"),
                )
                .expect("a base URL a test serves is loopback"),
            calendar: format!("{base}/calendar/v3"),
            mail: format!("{base}/gmail/v1"),
        }
    }

    /// The sign-in flow, whose token endpoint lieer is told to refresh its grant at.
    #[must_use]
    pub fn flow(&self) -> &AuthCode {
        &self.flow
    }

    #[must_use]
    pub fn calendar(&self) -> &str {
        &self.calendar
    }

    #[must_use]
    pub fn mail(&self) -> &str {
        &self.mail
    }
}
