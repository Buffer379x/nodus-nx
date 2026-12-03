//! Was eine Quelle über ein Objekt sagt, in einheitlicher Form.
use crate::Cidr;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    net::IpAddr,
};

/// Arten von Quelldatensätzen.
pub const RECORD_TYPES: [&str; 6] = ["host", "container", "vm", "device", "client", "disk"];

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct ObsAddr {
    pub ip: String,
    /// Siehe `SCOPES`.
    pub scope: String,
    /// Siehe `ASSIGNMENTS`.
    pub assignment: String,
    /// `false` bei festen Adressen gestoppter Container.
    pub observed: bool,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct ObsInterface {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mac: Option<String>,
    pub medium: String,
    /// Schlüssel des verbundenen Datensatzes derselben Integration.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub uplink_key: Option<String>,
    pub addresses: Vec<ObsAddr>,
}

/// Datensatz einer Quelle. `kind` ist eine der [`RECORD_TYPES`].
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Record {
    #[serde(skip)]
    pub kind: String,
    /// Dauerhafter Schlüssel in dieser Quelle.
    #[serde(skip)]
    pub key: String,
    /// Schlüssel des Hosts derselben Integration.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub host: Option<String>,
    /// `online`, `stopped` oder `offline`
    pub state: String,
    /// Werte für Felder eines Eintrags.
    pub fields: BTreeMap<String, String>,
    pub interfaces: Vec<ObsInterface>,
    /// Weitere Angaben ohne eigenes Feld, etwa SMART-Status.
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub extra: BTreeMap<String, String>,
}

impl Record {
    pub fn new(kind: &str, key: impl Into<String>) -> Self {
        Self { kind: kind.into(), key: key.into(), state: "online".into(), ..Default::default() }
    }
    /// Setzt ein Feld, wenn der Wert nicht leer ist. Steuerzeichen und Überlängen entfallen.
    pub fn set(&mut self, field: &str, value: impl AsRef<str>) -> &mut Self {
        let v = clean(value.as_ref());
        if !v.is_empty() {
            self.fields.insert(field.into(), v);
        }
        self
    }
    pub fn note(&mut self, field: &str, value: impl AsRef<str>) -> &mut Self {
        let v = clean(value.as_ref());
        if !v.is_empty() {
            self.extra.insert(field.into(), v);
        }
        self
    }
    /// Anzeigename, zur Not die MAC.
    pub fn label(&self) -> String {
        self.fields.get("name").or(self.fields.get("hostname")).cloned().or(self.macs().next().map(Into::into)).unwrap_or_default()
    }
    pub fn macs(&self) -> impl Iterator<Item = &str> {
        self.interfaces.iter().filter_map(|i| i.mac.as_deref())
    }
    /// Eigene Adressen im Netz, ohne interne und gemeinsam genutzte.
    pub fn lan_ips(&self) -> impl Iterator<Item = IpAddr> + '_ {
        self.interfaces.iter().flat_map(|i| &i.addresses).filter(|a| a.scope == "lan").filter_map(|a| a.ip.parse().ok())
    }
}

/// Texte fremder Systeme: eine Zeile, höchstens 300 Zeichen.
pub fn clean(s: &str) -> String {
    let t: String = s.chars().map(|c| if c.is_control() { ' ' } else { c }).take(300).collect();
    t.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Mehr Datensätze nimmt Nodus.nx von keiner Quelle an.
pub const MAX_RECORDS: usize = 5_000;

#[derive(Clone, Debug, PartialEq)]
pub struct ObsNetwork {
    pub name: String,
    pub cidr: Cidr,
    pub vlan: Option<i64>,
    pub gateway: Option<IpAddr>,
    pub dhcp: Option<(IpAddr, IpAddr)>,
}

/// Sicherungsjob einer Quelle. Zeiten in Millisekunden, Tage ab Montag gezählt.
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Job {
    #[serde(skip)]
    pub key: String,
    pub name: String,
    pub description: Option<String>,
    pub enabled: bool,
    /// Nächster geplanter Lauf, `repeat` etwa `1D`, leere `days` heißen jeden Tag.
    pub next: Option<i64>,
    pub repeat: Option<String>,
    pub days: Vec<u8>,
    pub keep: Option<String>,
    /// Art des Ziels, nie die Adresse.
    pub target: Option<String>,
    pub started: Option<i64>,
    pub finished: Option<i64>,
    /// Sekunden
    pub duration: Option<i64>,
    pub source_size: Option<i64>,
    pub source_files: Option<i64>,
    pub target_size: Option<i64>,
    pub versions: Option<i64>,
    pub error_at: Option<i64>,
    pub error: Option<String>,
}

/// Ergebnis eines Abgleichs. Nur Arten in `complete` dürfen etwas verschwinden lassen.
#[derive(Clone, Debug, Default)]
pub struct Snapshot {
    pub records: Vec<Record>,
    pub networks: Vec<ObsNetwork>,
    /// Vollständige Liste der Sicherungsjobs, wenn die Quelle welche kennt.
    pub jobs: Option<Vec<Job>>,
    pub complete: BTreeSet<&'static str>,
    /// Was nicht gelesen werden konnte, für das Protokoll.
    pub gaps: Vec<String>,
}

impl Snapshot {
    /// Begrenzt, was eine Quelle liefert: keine überlangen Schlüssel, saubere Namen, endliche Listen. `false` heißt zu viel.
    pub fn tidy(&mut self) -> bool {
        if self.records.len() > MAX_RECORDS || self.networks.len() > 500 || self.jobs.as_ref().is_some_and(|j| j.len() > 500) {
            return false;
        }
        let key = |k: &str| !k.is_empty() && k.len() <= 200 && !k.contains(char::is_control);
        let before = self.records.len();
        self.records.retain(|r| key(&r.key));
        if self.records.len() < before {
            self.gaps.push(format!("{} Datensätze ohne brauchbaren Schlüssel wurden übergangen.", before - self.records.len()));
        }
        for r in &mut self.records {
            r.host = r.host.take().filter(|h| key(h));
            r.interfaces.truncate(64);
            for i in &mut r.interfaces {
                i.name = i.name.take().map(|n| clean(&n));
                i.uplink_key = i.uplink_key.take().filter(|u| key(u));
                i.addresses.truncate(64);
            }
        }
        for n in &mut self.networks {
            n.name = clean(&n.name);
        }
        self.gaps.iter_mut().for_each(|g| *g = clean(g));
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snapshots_are_bounded() {
        let mut s = Snapshot { records: vec![Record::new("vm", "a\nb"), Record::new("vm", "x".repeat(300)), Record::new("vm", "gut")], ..Default::default() };
        s.records[2].interfaces = vec![ObsInterface { name: Some("eth\n0".into()), uplink_key: Some("x".repeat(300)), ..Default::default() }; 100];
        assert!(s.tidy());
        assert_eq!((s.records.len(), s.gaps.len(), s.records[0].interfaces.len()), (1, 1, 64));
        assert_eq!((s.records[0].interfaces[0].name.as_deref(), s.records[0].interfaces[0].uplink_key.as_deref()), (Some("eth 0"), None));
        s.records = vec![Record::new("vm", "x"); MAX_RECORDS + 1];
        assert!(!s.tidy());
    }

    #[test]
    fn foreign_text_is_tamed() {
        let mut r = Record::new("client", "1");
        r.set("name", " a\u{0}b\n\tc ").set("os", "  ").set("model", "x".repeat(999));
        assert_eq!(r.fields["name"], "a b c");
        assert!(!r.fields.contains_key("os"));
        assert_eq!(r.fields["model"].len(), 300);
    }
}
