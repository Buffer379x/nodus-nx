//! Lesender Zugriff auf angebundene Systeme. Regeln: docs/SECURITY.md.
mod client;
mod diag;
pub mod docker;
pub mod duplicati;
mod guard;
mod report;
mod secret;
mod tls;
pub mod unifi;
pub mod unraid;

pub use client::{BaseUrl, Client, Rule, Target};
pub use diag::Diagnosis;
pub use guard::Policy;
pub use report::{Point, Report, State};
pub use secret::Secret;

use nodus_core::Snapshot;

/// Angebundene Systeme: Kennung, Anzeigename.
pub const ADAPTERS: [(&str, &str); 4] = [("unraid", "Unraid"), ("unifi", "UniFi"), ("docker", "Docker"), ("duplicati", "Duplicati")];

/// Ob ein System ohne Zugang gar nicht abgefragt werden kann.
pub fn needs_secret(kind: &str) -> bool {
    kind != "docker"
}

/// Einstellungen eines Adapters, die nicht geheim sind.
#[derive(serde::Deserialize, serde::Serialize, Clone, Debug, Default)]
#[serde(default)]
pub struct Options {
    /// Datenträger lesen.
    pub disks: bool,
    /// Site-Kennung bei UniFi.
    pub site: Option<String>,
}

/// Liest alles, was der Adapter liefert.
pub async fn fetch(kind: &str, target: Target, secret: &Secret, o: &Options) -> Result<Snapshot, Diagnosis> {
    let mut s = match kind {
        "unraid" => unraid::fetch(&unraid::client(target, secret), o).await,
        "unifi" => unifi::fetch(&unifi::client(target, secret), o).await,
        "docker" => docker::fetch(&docker::client(target)).await,
        "duplicati" => duplicati::fetch(target, secret).await,
        _ => Err(Diagnosis::Unsupported),
    }?;
    if s.tidy() { Ok(s) } else { Err(Diagnosis::TooLarge) }
}

/// Liest ausschließlich Datenträger (einmalig und nur nach Bestätigung, damit schlafende Platten ruhen).
pub async fn fetch_disks(kind: &str, target: Target, secret: &Secret) -> Result<Snapshot, Diagnosis> {
    let mut s = match kind {
        "unraid" => unraid::fetch_disks(&unraid::client(target, secret)).await,
        _ => Err(Diagnosis::Unsupported),
    }?;
    if s.tidy() { Ok(s) } else { Err(Diagnosis::TooLarge) }
}

/// Prüft Verbindung, Rechte und Fähigkeiten. Das Ergebnis enthält keine Namen und Adressen.
pub async fn check(kind: &str, target: Target, secret: &Secret, o: &Options) -> Report {
    match kind {
        "unraid" => unraid::check(&unraid::client(target, secret), o).await,
        "unifi" => unifi::check(&unifi::client(target, secret), o).await,
        "docker" => docker::check(&docker::client(target)).await,
        "duplicati" => duplicati::check(target, secret).await,
        _ => Report::failed(&Diagnosis::Unsupported),
    }
}
