//! Zertifikate werden immer geprüft: gegen bekannte Stellen oder gegen einen hinterlegten Fingerabdruck.
use rustls::{
    client::{
        danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
        WebPkiServerVerifier,
    },
    crypto::{ring, verify_tls12_signature, verify_tls13_signature, CryptoProvider},
    pki_types::{pem::PemObject, CertificateDer, ServerName, UnixTime},
    CertificateError, ClientConfig, DigitallySignedStruct, Error, RootCertStore, SignatureScheme,
};
use sha2::{Digest, Sha256};
use std::sync::{Arc, Mutex, OnceLock};

/// SHA-256 des Zertifikats, so wie Browser ihn zeigen.
pub fn fingerprint(cert: &[u8]) -> String {
    Sha256::digest(cert).iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(":")
}

fn roots() -> Arc<RootCertStore> {
    static R: OnceLock<Arc<RootCertStore>> = OnceLock::new();
    R.get_or_init(|| {
        let mut s = RootCertStore::empty();
        if let Ok(list) = CertificateDer::pem_file_iter("/etc/ssl/certs/ca-certificates.crt") {
            s.add_parsable_certificates(list.flatten());
        }
        Arc::new(s)
    })
    .clone()
}

#[derive(Debug)]
struct Verifier {
    web: Option<Arc<WebPkiServerVerifier>>,
    pin: Option<String>,
    provider: Arc<CryptoProvider>,
    /// Zuletzt gesehener, nicht anerkannter Fingerabdruck.
    seen: Arc<Mutex<Option<String>>>,
}

impl ServerCertVerifier for Verifier {
    fn verify_server_cert(&self, cert: &CertificateDer<'_>, chain: &[CertificateDer<'_>], name: &ServerName<'_>, ocsp: &[u8], now: UnixTime) -> Result<ServerCertVerified, Error> {
        let fp = fingerprint(cert);
        let refuse = || {
            if let Ok(mut s) = self.seen.lock() {
                *s = Some(fp.clone());
            }
            Err(Error::InvalidCertificate(CertificateError::UnknownIssuer))
        };
        match &self.pin {
            Some(p) if *p == fp => Ok(ServerCertVerified::assertion()),
            Some(_) => refuse(),
            None => match self.web.as_ref().map(|w| w.verify_server_cert(cert, chain, name, ocsp, now)) {
                Some(Ok(v)) => Ok(v),
                _ => refuse(),
            },
        }
    }
    fn verify_tls12_signature(&self, m: &[u8], c: &CertificateDer<'_>, d: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        verify_tls12_signature(m, c, d, &self.provider.signature_verification_algorithms)
    }
    fn verify_tls13_signature(&self, m: &[u8], c: &CertificateDer<'_>, d: &DigitallySignedStruct) -> Result<HandshakeSignatureValid, Error> {
        verify_tls13_signature(m, c, d, &self.provider.signature_verification_algorithms)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider.signature_verification_algorithms.supported_schemes()
    }
}

/// Fingerabdruck, der zuletzt abgelehnt wurde.
pub type Seen = Arc<Mutex<Option<String>>>;

/// Einstellung für eine Verbindung und der Ort, an dem ein abgelehnter Fingerabdruck steht.
pub fn config(pin: Option<&str>) -> Result<(Arc<ClientConfig>, Seen), Error> {
    let provider = Arc::new(ring::default_provider());
    let seen = Arc::new(Mutex::new(None));
    let web = WebPkiServerVerifier::builder_with_provider(roots(), provider.clone()).build().ok();
    let v = Verifier { web, pin: pin.map(Into::into), provider: provider.clone(), seen: seen.clone() };
    let c = ClientConfig::builder_with_provider(provider).with_safe_default_protocol_versions()?.dangerous().with_custom_certificate_verifier(Arc::new(v)).with_no_client_auth();
    Ok((Arc::new(c), seen))
}
