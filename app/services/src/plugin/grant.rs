//! One named authority the host holds for a plugin: how it is signed in, what it is for, which
//! parts of its consent it signs in for, and where it may be sent.

use std::collections::BTreeSet;
use std::marker::PhantomData;

use suzatary_health::health::plugin::{CredentialName, ManifestError, PluginName};

use suzatary_grant::{Flow, Needs, UnknownPart};

use super::{Place, Places, Purpose, Use};

/// One plugin's use of an account's grant. The account's grant is the credential `name`, kept by
/// the host and signed in by `flow`; the plugin whose namespace holds the name declares both. A
/// plugin that names another's grant shares that name and flow, and holds its own purpose,
/// parts and places, so it is admitted for nothing the other declares.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grant {
    name: CredentialName,
    flow: Flow,
    purpose: Purpose,
    /// The parts of the flow's consent it signs in for: one or more for an authorization code,
    /// none for a flow that has no parts.
    needs: Needs,
    places: Places,
}

/// A grant that admits the use `U` at one place: the door that use goes through takes one, and
/// only [`Grant::admit`] makes one.
///
/// ```compile_fail
/// use suzatary_services::plugin::{Admitted, Grant, Reads};
/// fn forged(grant: Grant) -> Admitted<Reads> {
///     Admitted { grant, uses: std::marker::PhantomData }
/// }
/// ```
#[derive(Debug)]
pub struct Admitted<U: Use> {
    grant: Grant,
    uses: PhantomData<U>,
}

/// Why a grant does not admit a use.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum Unadmitted {
    #[error("{grant} is not granted to {wanted}")]
    Purpose {
        grant: CredentialName,
        wanted: &'static str,
    },
    #[error("{grant} does not reach {place}")]
    Place {
        grant: CredentialName,
        place: String,
    },
}

impl Grant {
    /// `plugin`'s grant, through the checks its table goes through. [`super::Allowed::with_grant`]
    /// also holds its places to the plugin's.
    ///
    /// # Errors
    /// A name outside the namespace, an empty purpose, or parts its flow cannot hold.
    pub fn declare(
        plugin: &PluginName,
        name: &str,
        flow: Flow,
        purpose: &[String],
        parts: &[String],
        places: Places,
    ) -> Result<Self, ManifestError> {
        Ok(Self {
            name: CredentialName::parse(plugin, name)?,
            purpose: Purpose::parse(name, purpose)?,
            needs: needs(name, &flow, parts)?,
            flow,
            places,
        })
    }

    /// The grant of another plugin's namespace that a check stands in for, because it holds no
    /// instance: it signs in at the token endpoint a tape answers, and holds no parts, which only
    /// the instance's own flow can check.
    ///
    /// # Errors
    /// A name that is no plugin's credential, or an empty purpose.
    pub(crate) fn replayed(
        name: &str,
        purpose: &[String],
        places: Places,
    ) -> Result<Self, ManifestError> {
        Ok(Self {
            name: CredentialName::parse_owned(name)?,
            flow: Flow::DeviceCode(suzatary_grant::DeviceCode::replayed()),
            purpose: Purpose::parse(name, purpose)?,
            needs: Needs::default(),
            places,
        })
    }

    /// The same account's grant, used by another plugin for its own purpose, parts and places.
    ///
    /// # Errors
    /// An empty purpose, or parts this grant's flow cannot hold.
    pub(crate) fn share(
        &self,
        purpose: &[String],
        parts: &[String],
        places: Places,
    ) -> Result<Self, ManifestError> {
        let name = self.name.as_str();
        Ok(Self {
            name: self.name.clone(),
            flow: self.flow.clone(),
            purpose: Purpose::parse(name, purpose)?,
            needs: needs(name, &self.flow, parts)?,
            places,
        })
    }

    #[must_use]
    pub fn name(&self) -> &CredentialName {
        &self.name
    }

    #[must_use]
    pub fn flow(&self) -> &Flow {
        &self.flow
    }

    #[must_use]
    pub fn purpose(&self) -> Purpose {
        self.purpose
    }

    #[must_use]
    pub fn places(&self) -> &Places {
        &self.places
    }

    #[must_use]
    pub(crate) fn needs(&self) -> &Needs {
        &self.needs
    }

    /// The witness that this grant may be used for `U` at `place`.
    ///
    /// # Errors
    /// [`Unadmitted::Purpose`] when its purpose leaves out `U`, else [`Unadmitted::Place`] when
    /// it does not reach `place`.
    pub fn admit<U: Use>(&self, place: Place<'_>) -> Result<Admitted<U>, Unadmitted> {
        if !self.purpose.admits::<U>() {
            Err(Unadmitted::Purpose {
                grant: self.name.clone(),
                wanted: U::WORD,
            })
        } else if !self.places.admits(place) {
            Err(Unadmitted::Place {
                grant: self.name.clone(),
                place: place.to_string(),
            })
        } else {
            Ok(Admitted {
                grant: self.clone(),
                uses: PhantomData,
            })
        }
    }
}

impl<U: Use> Admitted<U> {
    /// The credential its value is kept under.
    #[must_use]
    pub fn name(&self) -> &CredentialName {
        &self.grant.name
    }

    #[must_use]
    pub fn flow(&self) -> &Flow {
        &self.grant.flow
    }

    /// The parts a sign-in for this use asks the token endpoint for.
    #[must_use]
    pub fn needs(&self) -> &Needs {
        &self.grant.needs
    }
}

/// The parts `parts` names, as `flow` can hold them.
fn needs(grant: &str, flow: &Flow, parts: &[String]) -> Result<Needs, ManifestError> {
    let refused = |why: String| ManifestError::GrantParts {
        grant: grant.to_owned(),
        why,
    };
    let named: BTreeSet<String> = parts.iter().cloned().collect();
    if named.len() != parts.len() {
        return Err(refused("a part is named twice".to_owned()));
    }
    match flow {
        Flow::AuthCode(_) if named.is_empty() => {
            Err(refused("it names no part it needs".to_owned()))
        }
        Flow::AuthCode(code) => code
            .parts()
            .needs(&named)
            .map_err(|UnknownPart(part)| refused(format!("its flow declares no part {part:?}"))),
        Flow::Password | Flow::DeviceCode(_) | Flow::JwtBearer(_) if named.is_empty() => {
            Ok(Needs::default())
        }
        Flow::Password | Flow::DeviceCode(_) | Flow::JwtBearer(_) => {
            Err(refused("its flow has no parts".to_owned()))
        }
    }
}

#[cfg(test)]
mod tests {
    use suzatary_health::health::plugin::Server;

    use super::super::{Reads, Sends};
    use super::*;

    fn device() -> Flow {
        Flow::DeviceCode(suzatary_grant::DeviceCode::replayed())
    }

    fn grant(purpose: &[&str]) -> Grant {
        let purpose: Vec<String> = purpose.iter().map(|word| (*word).to_owned()).collect();
        let server = Places::parse("G", Some("imap.example.test:993"), None, &[]).expect("places");
        Grant::declare(
            &PluginName::known("mail"),
            "PLUGIN_MAIL_G",
            device(),
            &purpose,
            &[],
            server,
        )
        .expect("a grant")
    }

    /// A security boundary: a read grant never reaches a door that sends, and a send grant
    /// never one that reads.
    #[test]
    fn a_grant_admits_only_the_uses_its_purpose_names() {
        let here = Server::parse("imap.example.test:993").expect("a server");
        let at = Place::Server(&here);
        let wanted = |refused: Unadmitted| match refused {
            Unadmitted::Purpose { wanted, .. } => wanted,
            Unadmitted::Place { .. } => "a place",
        };
        let read = grant(&["read"]);
        assert!(read.admit::<Reads>(at).is_ok());
        assert_eq!(read.admit::<Sends>(at).map_err(wanted).err(), Some("send"));
        let send = grant(&["send"]);
        assert!(send.admit::<Sends>(at).is_ok());
        assert_eq!(send.admit::<Reads>(at).map_err(wanted).err(), Some("read"));
        let both = grant(&["read", "send"]);
        assert!(both.admit::<Reads>(at).is_ok() && both.admit::<Sends>(at).is_ok());
        let there = Server::parse("imap.example.test:143").expect("a server");
        assert_eq!(
            both.admit::<Reads>(Place::Server(&there))
                .map_err(wanted)
                .err(),
            Some("a place")
        );
    }
}
