//! Zugangsdaten verschlüsselt ablegen. Grenzen: docs/SECURITY.md.
use crate::{Error, Result};
use argon2::{Algorithm, Argon2, Params, Version};
use chacha20poly1305::{
    aead::{Aead, KeyInit, Payload},
    XChaCha20Poly1305, XNonce,
};
use std::path::Path;
use zeroize::Zeroizing;

pub struct Vault {
    key: Zeroizing<[u8; 32]>,
}

pub(crate) fn random<const N: usize>() -> Result<[u8; N]> {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).map_err(|e| Error::Io(std::io::Error::other(e.to_string())))?;
    Ok(b)
}

impl Vault {
    /// Liest den Schlüssel oder erzeugt ihn beim ersten Start.
    pub fn open(path: &Path) -> Result<Self> {
        match std::fs::read(path) {
            Ok(b) => {
                let key: [u8; 32] = b.as_slice().try_into().map_err(|_| Error::Invalid { field: None, message: format!("{} ist keine Schlüsseldatei (32 Byte erwartet).", path.display()) })?;
                Ok(Self { key: Zeroizing::new(key) })
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                use std::{io::Write, os::unix::fs::OpenOptionsExt};
                let key = random::<32>()?;
                let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(path)?;
                f.write_all(&key)?;
                f.sync_all()?;
                Ok(Self { key: Zeroizing::new(key) })
            }
            Err(e) => Err(e.into()),
        }
    }

    /// Schlüssel aus einem Passwort, für Sicherungen mit Zugangsdaten.
    pub fn from_password(password: &str, salt: &[u8]) -> Result<Self> {
        let bad = || Error::invalid("password", "Das Passwort ist nicht verwendbar.");
        let p = Params::new(64 * 1024, 3, 1, Some(32)).map_err(|_| bad())?;
        let mut key = Zeroizing::new([0u8; 32]);
        Argon2::new(Algorithm::Argon2id, Version::V0x13, p).hash_password_into(password.as_bytes(), salt, key.as_mut()).map_err(|_| bad())?;
        Ok(Self { key })
    }

    /// `context` bindet den Text an seinen Ort, damit er nicht vertauscht werden kann.
    pub fn seal(&self, context: &str, plain: &str) -> Result<Vec<u8>> {
        let nonce = random::<24>()?;
        let c = XChaCha20Poly1305::new((&*self.key).into());
        let text = c.encrypt(&XNonce::from(nonce), Payload { msg: plain.as_bytes(), aad: context.as_bytes() }).map_err(|_| Error::Io(std::io::Error::other("Verschlüsseln")))?;
        Ok([&nonce[..], &text].concat())
    }

    pub fn open_sealed(&self, context: &str, sealed: &[u8]) -> Option<Zeroizing<String>> {
        let (nonce, text) = sealed.split_first_chunk::<24>()?;
        let c = XChaCha20Poly1305::new((&*self.key).into());
        let plain = Zeroizing::new(c.decrypt(&XNonce::from(*nonce), Payload { msg: text, aad: context.as_bytes() }).ok()?);
        Some(Zeroizing::new(String::from_utf8(plain.to_vec()).ok()?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sealed_is_bound() {
        let d = tempfile::tempdir().unwrap();
        let p = d.path().join("secret.key");
        let v = Vault::open(&p).unwrap();
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&p).unwrap().permissions().mode() & 0o777, 0o600);
        let s = v.seal("integration:1", "geheim").unwrap();
        assert!(!s.windows(6).any(|w| w == b"geheim"));
        assert_ne!(s, v.seal("integration:1", "geheim").unwrap());
        // Derselbe Schlüssel nach Neustart, anderer Ort oder anderer Schlüssel scheitert.
        assert_eq!(Vault::open(&p).unwrap().open_sealed("integration:1", &s).unwrap().as_str(), "geheim");
        assert!(v.open_sealed("integration:2", &s).is_none());
        assert!(Vault::open(&d.path().join("anderer")).unwrap().open_sealed("integration:1", &s).is_none());
        assert!(v.open_sealed("integration:1", &s[..10]).is_none());
        std::fs::write(&p, b"kurz").unwrap();
        assert!(Vault::open(&p).is_err());
    }

    #[test]
    fn passwords() {
        let a = Vault::from_password("ein langes passwort", b"0123456789abcdef").unwrap();
        let s = a.seal("x", "geheim").unwrap();
        assert!(Vault::from_password("ein langes passwort", b"0123456789abcdef").unwrap().open_sealed("x", &s).is_some());
        assert!(Vault::from_password("anderes passwort", b"0123456789abcdef").unwrap().open_sealed("x", &s).is_none());
    }
}
