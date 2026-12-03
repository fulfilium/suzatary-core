//! One named authority the host holds for a plugin: how it is signed in, what it is for and
//! where it may be sent.

use std::marker::PhantomData;

use suzatary_health::health::plugin::{CredentialName, ManifestError, PluginName};

use super::{Place, Places, Purpose, Use};

/// A grant, as a `[[plugins.grants]]` table declares it. Its name is a credential in its
/// plugin's namespace, under which the host keeps its value; a plugin never sees the value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grant {
    name: CredentialName,
    flow: Flow,
    purpose: Purpose,
    places: Places,
}

/// How the host signs in with a grant's value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Flow {
    /// The value is a password: IMAP `LOGIN`.
    Password,
    /// The value is a bearer token the device-code flow minted: IMAP `AUTHENTICATE XOAUTH2`.
    DeviceCode,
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

impl Flow {
    fn parse(text: &str) -> Result<Self, ManifestError> {
        match text {
            "password" => Ok(Flow::Password),
            "device-code" => Ok(Flow::DeviceCode),
            _ => Err(ManifestError::BadFlow(text.to_owned())),
        }
    }
}

impl Grant {
    /// `plugin`'s grant, through the checks its table goes through. [`super::Allowed::with_grant`]
    /// also holds its places to the plugin's.
    ///
    /// # Errors
    /// A name outside the namespace, a flow the host does not sign in with, or an empty purpose.
    pub fn declare(
        plugin: &PluginName,
        name: &str,
        flow: &str,
        purpose: &[String],
        places: Places,
    ) -> Result<Self, ManifestError> {
        Ok(Self {
            name: CredentialName::parse(plugin, name)?,
            flow: Flow::parse(flow)?,
            purpose: Purpose::parse(name, purpose)?,
            places,
        })
    }

    #[must_use]
    pub fn name(&self) -> &CredentialName {
        &self.name
    }

    #[must_use]
    pub fn places(&self) -> &Places {
        &self.places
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
    pub fn flow(&self) -> Flow {
        self.grant.flow
    }
}

#[cfg(test)]
mod tests {
    use suzatary_health::health::plugin::Server;

    use super::super::{Reads, Sends};
    use super::*;

    fn grant(purpose: &[&str]) -> Grant {
        let purpose: Vec<String> = purpose.iter().map(|word| (*word).to_owned()).collect();
        let server = Places::parse("G", Some("imap.example.test:993"), None, &[]).expect("places");
        Grant::declare(
            &PluginName::known("mail"),
            "PLUGIN_MAIL_G",
            "device-code",
            &purpose,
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
