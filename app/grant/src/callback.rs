//! What a consent's callback says, read once from its query.

use suzatary_base::capability::Secret;

use crate::State;

/// An authorization code, as a callback carries it: sent once, to the token endpoint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Code(Secret);

impl Code {
    /// The code itself, for the token request alone.
    #[must_use]
    pub fn expose(&self) -> &str {
        self.0.expose()
    }
}

/// What a callback says: the state it names, and either a code or the provider's refusal. A query
/// naming no state the box could have drawn is no callback at all.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Callback {
    /// The owner consented.
    Code { state: State, code: Code },
    /// The owner declined, or the provider refused the request.
    Refused {
        state: State,
        /// The provider's `error`, which is no secret.
        error: String,
    },
}

impl Callback {
    /// Its error never quotes a code.
    pub fn of_query(
        state: Option<&str>,
        code: Option<&str>,
        error: Option<&str>,
    ) -> Result<Self, String> {
        let state = state
            .and_then(State::parse)
            .ok_or("the callback names no state this box draws")?;
        match (code, error) {
            (_, Some(error)) => Ok(Callback::Refused {
                state,
                error: suzatary_base::spelling::shorten(error, 100).to_owned(),
            }),
            (Some(code), None)
                if !code.is_empty()
                    && code.len() <= 1024
                    && code.bytes().all(|b| b.is_ascii_graphic()) =>
            {
                Ok(Callback::Code {
                    state,
                    code: Code(Secret::new(code)),
                })
            }
            (Some(_), None) => Err("the callback's code is not one the provider issues".to_owned()),
            (None, None) => Err("the callback carries neither a code nor an error".to_owned()),
        }
    }

    #[must_use]
    pub fn state(&self) -> &State {
        match self {
            Callback::Code { state, .. } | Callback::Refused { state, .. } => state,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_callback_is_a_code_a_refusal_or_nothing() {
        let state = "dBjftJeZ4CVP-mJ92K27uhbUJU1p1r_wW1gFWFOEjXk";
        assert!(matches!(
            Callback::of_query(Some(state), None, Some("access_denied")),
            Ok(Callback::Refused { error, .. }) if error == "access_denied"
        ));
        assert!(Callback::of_query(None, Some("4/code"), None).is_err());
        assert!(Callback::of_query(Some("forged"), Some("4/code"), None).is_err());
        assert!(Callback::of_query(Some(state), None, None).is_err());
        assert!(Callback::of_query(Some(state), Some("a code"), None).is_err());
        let said = Callback::of_query(Some(state), Some("4/secret code"), None).expect_err("no");
        assert!(!said.contains("secret"), "{said}");
    }
}
