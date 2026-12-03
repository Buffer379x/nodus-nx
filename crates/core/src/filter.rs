//! Geschriebene Filter: `vlan:33 -status:gestoppt "freier text"`.
use crate::{kind_name, text::fold, Entity, Inventory, SOURCES};
use serde::Serialize;

/// Schlüssel, Beschreibung, Vergleich am Wortanfang.
pub const KEYS: [(&str, &str, bool); 14] = [
    ("vlan", "VLAN-Nummer", false),
    ("status", "Zustand", false),
    ("quelle", "Herkunft der Daten", false),
    ("art", "Geräteart", false),
    ("host", "Läuft auf", false),
    ("netz", "Netz", false),
    ("kategorie", "Kategorie", false),
    ("tag", "Schlagwort", false),
    ("hersteller", "Hersteller", false),
    ("standort", "Standort", false),
    ("uplink", "Verbunden mit", false),
    ("ist", "Merkmal", false),
    ("ip", "Adresse beginnt mit", true),
    ("mac", "MAC beginnt mit", true),
];

#[derive(Debug, PartialEq)]
pub enum Token {
    Text(String),
    Key { key: String, not: bool, values: Vec<String> },
}

#[derive(Debug, Default, Serialize)]
pub struct Parsed {
    #[serde(skip)]
    pub tokens: Vec<Token>,
    /// Unbekannte Schlüssel. Sie werden ignoriert und gemeldet.
    pub unknown: Vec<String>,
}

pub fn parse(q: &str) -> Parsed {
    let mut p = Parsed::default();
    for raw in split(q) {
        let body = raw.strip_prefix('-').unwrap_or(&raw);
        if let Some((k, v)) = body.split_once(':')
            && !k.is_empty()
            // „fd::1“ und „http://…“ sind freier Text.
            && !v.starts_with([':', '/'])
            && k.chars().all(char::is_alphabetic)
        {
            let key = fold(k);
            if !KEYS.iter().any(|x| x.0 == key) {
                p.unknown.push(k.into());
                continue;
            }
            let values: Vec<String> = fold(&v.replace('"', "")).split(',').map(str::trim).filter(|s| !s.is_empty()).map(Into::into).collect();
            if !values.is_empty() {
                p.tokens.push(Token::Key { key, not: body.len() != raw.len(), values });
            }
            continue;
        }
        let t = fold(&raw.replace('"', ""));
        if !t.is_empty() {
            p.tokens.push(Token::Text(t));
        }
    }
    p
}

/// Trennt an Leerzeichen außerhalb von Anführungszeichen.
fn split(q: &str) -> Vec<String> {
    let (mut out, mut cur, mut quoted) = (vec![], String::new(), false);
    for c in q.chars() {
        if c == '"' {
            quoted = !quoted;
        }
        if c.is_whitespace() && !quoted {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(c);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Werte eines Schlüssels für einen Eintrag, kleingeschrieben.
pub fn values(inv: &Inventory, e: &Entity, key: &str, now: i64) -> Vec<String> {
    let nets = || e.addresses().filter_map(|a| inv.network(a.network?));
    let opt = |o: Option<&str>| o.filter(|s| !s.is_empty()).map(fold).into_iter().collect::<Vec<_>>();
    match key {
        "vlan" => nets().filter_map(|n| n.vlan).map(|v| v.to_string()).collect(),
        "netz" => nets().map(|n| fold(&n.name)).collect(),
        "status" => {
            let mut v = vec![e.status_name().to_string()];
            if e.status == "online" && e.archived_at.is_none() {
                v.push("online".into());
            }
            v
        }
        "quelle" => SOURCES.iter().filter(|s| e.sources.iter().any(|x| x == s.0)).map(|s| fold(s.1)).collect(),
        "art" => vec![fold(kind_name(&e.kind))],
        "host" => opt(e.host.and_then(|h| inv.entity(h)).map(|h| h.name.as_str())),
        "kategorie" => vec![fold(inv.category_name(e.category).unwrap_or("ohne"))],
        "tag" => e.tags.iter().filter_map(|t| inv.tag_name(*t)).map(fold).collect(),
        "hersteller" => opt(e.vendor.as_deref()),
        "standort" => opt(e.location.as_deref()),
        "uplink" => e.interfaces.iter().filter_map(|i| inv.entity(i.uplink?)).map(|u| fold(&u.name)).collect(),
        "ip" => e.addresses().map(|a| a.ip.to_string()).collect(),
        "mac" => e.interfaces.iter().filter_map(|i| i.mac.clone()).collect(),
        "ist" => FLAGS.iter().filter(|f| flag(inv, e, f, now)).map(|f| f.to_string()).collect(),
        _ => vec![],
    }
}

pub const FLAGS: [&str; 7] = ["neu", "archiviert", "konflikt", "manuell", "dokumentiert", "mehrfach", "offen"];
pub const NEW_MS: i64 = 7 * 24 * 3600 * 1000;

pub fn flag(inv: &Inventory, e: &Entity, f: &str, now: i64) -> bool {
    match f {
        "neu" => e.archived_at.is_none() && e.first_seen.is_some_and(|t| now - t < NEW_MS),
        "archiviert" => e.archived_at.is_some(),
        "konflikt" => inv.in_conflict(e.id),
        "manuell" => !e.overridden.is_empty(),
        "dokumentiert" => e.is_documented_only(),
        "mehrfach" => e.interfaces.len() > 1,
        "offen" => e.kind == "unknown",
        _ => false,
    }
}

/// Text, in dem die freie Suche sucht.
pub fn haystack(inv: &Inventory, e: &Entity) -> String {
    let mut h = fold(&e.name);
    let mut add = |s: &str| {
        h.push('\n');
        h.push_str(&fold(s));
    };
    for s in [&e.hostname, &e.vendor, &e.model, &e.os, &e.location, &e.description, &e.url, &e.image, &e.ports].into_iter().flatten() {
        add(s);
    }
    for i in &e.interfaces {
        i.mac.iter().chain(&i.name).chain(&i.uplink_detail).for_each(|s| add(s));
        i.addresses.iter().for_each(|a| add(&a.ip.to_string()));
    }
    e.tags.iter().filter_map(|t| inv.tag_name(*t)).for_each(&mut add);
    e.custom.values().for_each(|s| add(s));
    h
}

/// Archivierte Einträge erscheinen nur, wenn ausdrücklich nach ihnen gefragt wird.
pub fn wants_archived(p: &Parsed) -> bool {
    p.tokens.iter().any(|t| matches!(t, Token::Key { key, values, .. } if matches!(key.as_str(), "ist" | "status") && values.iter().any(|v| v == "archiviert")))
}

pub fn matches(inv: &Inventory, e: &Entity, p: &Parsed, now: i64) -> bool {
    p.tokens.iter().all(|t| match t {
        Token::Text(s) => haystack(inv, e).contains(s.as_str()),
        Token::Key { key, not, values: want } => {
            let prefix = KEYS.iter().any(|k| k.0 == key && k.2);
            let got = values(inv, e, key, now);
            let hit = want.iter().any(|w| got.iter().any(|g| if prefix { g.starts_with(w.as_str()) } else { g == w }));
            hit != *not
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::tests::*;

    fn q(s: &str) -> Vec<i64> {
        let mut c = ent(2, "Küche Licht", vec![iface(Some("00:00:5e:00:53:02"), vec![addr("10.77.2.6", Some(2))])]);
        c.kind = "iot".into();
        c.vendor = Some("Beispiel GmbH".into());
        c.host = Some(1);
        let mut old = ent(3, "alt", vec![]);
        old.archived_at = Some(5);
        let i = inv(vec![ent(1, "atlas", vec![iface(None, vec![addr("10.77.1.5", Some(1))])]), c, old], vec![net(1, "10.77.1.0/24"), net(2, "10.77.2.0/24")]);
        let p = parse(s);
        i.entities.iter().filter(|e| matches(&i, e, &p, 0)).map(|e| e.id).collect()
    }

    #[test]
    fn filters() {
        assert_eq!(q(""), [1, 2, 3]);
        assert_eq!(q("vlan:2"), [2]);
        assert_eq!(q("vlan:1,2"), [1, 2]);
        assert_eq!(q("-vlan:2"), [1, 3]);
        assert_eq!(q("küche"), [2]);
        assert_eq!(q("KÜCHE licht"), [2]);
        assert_eq!(q("hersteller:\"Beispiel GmbH\""), [2]);
        assert_eq!(q("ip:10.77.1"), [1]);
        assert_eq!(q("mac:00:00:5e"), [2]);
        assert_eq!(q("host:atlas"), [2]);
        assert_eq!(q("ist:archiviert"), [3]);
        assert_eq!(q("status:archiviert"), [3]);
        assert_eq!(q("vlan:"), [1, 2, 3]);
    }

    #[test]
    fn unknown_keys_are_reported() {
        let p = parse("farbe:rot atlas");
        assert_eq!(p.unknown, ["farbe"]);
        assert_eq!(p.tokens, [Token::Text("atlas".into())]);
        // Eine MAC oder IPv6 als freier Text ist kein Schlüssel.
        assert!(parse("00:00:5e:00").unknown.is_empty());
        for s in ["2001:db8::1", "fd::1", "http://atlas"] {
            assert!(parse(s).unknown.is_empty(), "{s}");
        }
    }
}
