//! One certificate a server must present, byte for byte, in place of a root store.
//!
//! The Proton Bridge's self-signed certificate is marked as a CA, which webpki refuses as an end
//! entity, so it is pinned and not trusted through roots. The handshake signature is still checked
//! against the pinned certificate's key, so a replayed certificate fails.

use std::fmt;
use std::sync::Arc;

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::crypto::{WebPkiSupportedAlgorithms, verify_tls12_signature, verify_tls13_signature};
use rustls::{CertificateError, DigitallySignedStruct, OtherError, SignatureScheme};
use rustls_pki_types::{CertificateDer, ServerName, UnixTime};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin(CertificateDer<'static>);

impl Pin {
    #[must_use]
    pub fn new(certificate: CertificateDer<'static>) -> Self {
        Self(certificate)
    }

    /// A client config over `ring` that trusts this certificate and nothing else. The provider is
    /// passed, so no process-wide default is installed or read.
    ///
    /// # Errors
    /// When `ring` offers none of the default protocol versions.
    pub fn client_config(&self) -> Result<rustls::ClientConfig, rustls::Error> {
        let provider = Arc::new(rustls::crypto::ring::default_provider());
        let verifier = Pinned {
            certificate: self.0.clone(),
            algorithms: provider.signature_verification_algorithms,
        };
        Ok(rustls::ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()?
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(verifier))
            .with_no_client_auth())
    }
}

#[derive(Debug)]
struct Pinned {
    certificate: CertificateDer<'static>,
    algorithms: WebPkiSupportedAlgorithms,
}

/// Its `Debug` is the sentence, because rustls prints the inner error with `{:?}`.
#[derive(thiserror::Error)]
#[error("the server's certificate is not the pinned certificate")]
struct NotThePin;

impl fmt::Debug for NotThePin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

impl ServerCertVerifier for Pinned {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        if end_entity.as_ref() == self.certificate.as_ref() {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(rustls::Error::InvalidCertificate(CertificateError::Other(
                OtherError(Arc::new(NotThePin)),
            )))
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls12_signature(message, cert, dss, &self.algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(message, cert, dss, &self.algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.algorithms.supported_schemes()
    }
}

#[cfg(test)]
mod tests {
    use rustls_pki_types::pem::PemObject as _;

    use super::*;

    const BRIDGE_CERT: &[u8] = include_bytes!("../../io-mail/tests/fixtures/bridge-cert.pem");
    const OTHER_CERT: &[u8] = include_bytes!("../../io-mail/tests/fixtures/other-cert.pem");

    fn cert(pem: &[u8]) -> CertificateDer<'static> {
        CertificateDer::from_pem_slice(pem).expect("the fixture parses")
    }

    #[test]
    fn the_verifier_accepts_the_pin_and_nothing_else() {
        let pinned = Pinned {
            certificate: cert(BRIDGE_CERT),
            algorithms: rustls::crypto::ring::default_provider().signature_verification_algorithms,
        };
        let name =
            ServerName::IpAddress(std::net::IpAddr::from(std::net::Ipv4Addr::LOCALHOST).into());
        let now = UnixTime::now();
        assert!(
            pinned
                .verify_server_cert(&cert(BRIDGE_CERT), &[], &name, &[], now)
                .is_ok()
        );
        assert!(
            pinned
                .verify_server_cert(&cert(OTHER_CERT), &[], &name, &[], now)
                .is_err()
        );
    }
}
