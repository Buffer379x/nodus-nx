//! Zuordnung eines Quelldatensatzes zu einem Eintrag. Regeln: docs/SYNCHRONIZATION.md.
use crate::{mac, Entity, Id, Interface, Inventory, Record};
use serde::Serialize;
use std::{collections::HashSet, net::IpAddr};

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Medium,
    High,
    Certain,
}

impl Level {
    pub fn id(self) -> &'static str {
        match self {
            Level::Medium => "medium",
            Level::High => "high",
            Level::Certain => "certain",
        }
    }
    fn lower(self) -> Option<Self> {
        match self {
            Level::Certain => Some(Level::High),
            Level::High => Some(Level::Medium),
            Level::Medium => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Match {
    pub entity: Id,
    pub level: Level,
    pub reasons: Vec<String>,
    pub against: Vec<String>,
}

#[derive(Debug, PartialEq)]
pub enum Decision {
    /// Genau ein Kandidat auf ausreichender Stufe.
    Link(Match),
    /// Vorschläge für die Prüfliste.
    Ask(Vec<Match>),
    Nothing,
}

/// Was über den Datensatz hinaus bekannt ist.
#[derive(Default)]
pub struct Context {
    /// Eintrag, auf dem der Datensatz läuft.
    pub host: Option<Id>,
    /// Von Hand gewählter Eintrag für den Host.
    pub chosen: Option<Id>,
    /// Einträge, mit denen dieser Datensatz getrennt bleiben soll.
    pub separate: HashSet<Id>,
    /// Einträge, die schon einen anderen Datensatz derselben Art und Integration tragen.
    pub taken: HashSet<Id>,
    /// Eintrag, der nur aus diesem Datensatz besteht.
    pub own: Option<Id>,
}

/// Namen vergleichen ohne Groß, klein und Trennzeichen.
pub fn norm(s: &str) -> String {
    normal(s).collect()
}

fn normal(s: &str) -> impl Iterator<Item = char> + '_ {
    s.chars().flat_map(char::to_lowercase).filter(|c| c.is_alphanumeric())
}

/// Wie `norm(s) == n`, ohne Zwischenspeicher. Läuft für jedes Paar aus Datensatz und Eintrag.
fn same(s: &str, n: &str) -> bool {
    normal(s).eq(n.chars())
}

fn host_part(s: &str) -> &str {
    s.split('.').next().unwrap_or(s)
}

/// Hostname ohne Domäne, ohne `.lan` und `.wifi`.
fn short(s: &str) -> String {
    norm(host_part(s))
}

/// Was je Datensatz nur einmal zu berechnen ist.
struct Seek<'a> {
    name: &'a str,
    norm: String,
    names: Vec<String>,
    ips: Vec<IpAddr>,
    nets: HashSet<Id>,
}

impl<'a> Seek<'a> {
    fn new(inv: &Inventory, r: &'a Record) -> Self {
        let get = |k: &str| r.fields.get(k).map(String::as_str).unwrap_or_default();
        let (name, hostname) = (get("name"), get("hostname"));
        let ips: Vec<IpAddr> = r.lan_ips().collect();
        Self {
            name,
            norm: norm(name),
            names: [name, hostname].iter().filter(|s| !s.is_empty()).map(|s| short(s)).filter(|s| s.len() > 1).collect(),
            nets: ips.iter().flat_map(|ip| inv.networks.iter().filter(|n| n.cidr.contains(*ip)).map(|n| n.id)).collect(),
            ips,
        }
    }
}

const NETGEAR: [&str; 3] = ["gateway", "switch", "ap"];

pub fn decide(inv: &Inventory, r: &Record, c: &Context) -> Decision {
    if let Some(e) = c.chosen.and_then(|id| inv.entity(id)) {
        return Decision::Link(Match { entity: e.id, level: Level::Certain, reasons: vec!["von Hand gewählt".into()], against: vec![] });
    }
    let seek = Seek::new(inv, r);
    let mut m: Vec<Match> = inv.entities.iter().filter(|e| e.archived_at.is_none() && Some(e.id) != c.own && !c.separate.contains(&e.id)).filter_map(|e| judge(inv, e, r, c, &seek)).collect();
    m.sort_by(|a, b| b.level.cmp(&a.level).then(a.entity.cmp(&b.entity)));
    let Some(top) = m.first().map(|x| x.level) else { return Decision::Nothing };
    if top > Level::Medium && m.iter().filter(|x| x.level == top).count() == 1 {
        return Decision::Link(m.swap_remove(0));
    }
    m.retain(|x| x.level == top);
    m.truncate(5);
    for x in &mut m {
        x.level = Level::Medium;
    }
    Decision::Ask(m)
}

fn judge(inv: &Inventory, e: &Entity, r: &Record, c: &Context, k: &Seek) -> Option<Match> {
    let name = k.name;
    let same_name = [Some(e.name.as_str()), e.hostname.as_deref()].into_iter().flatten().any(|n| k.names.iter().any(|x| same(host_part(n), x)) || (!name.is_empty() && same(n, &k.norm)));
    // Eine vergangene Adresse ist kein Merkmal mehr.
    let shared_ip: Option<IpAddr> = k.ips.iter().copied().find(|ip| e.addresses().any(|a| a.ip == *ip && a.scope == "lan" && a.state != crate::state::HISTORICAL));
    let same_net = e.addresses().filter_map(|a| a.network).any(|n| k.nets.contains(&n));
    let mac = r.macs().find(|m| e.interfaces.iter().any(|i| holds(i, m)));
    // Eine MAC, die bei mehreren Einträgen steht, beweist nichts.
    let unique = |m: &str| !inv.entities.iter().any(|x| x.archived_at.is_none() && x.id != e.id && Some(x.id) != c.own && x.interfaces.iter().any(|i| holds(i, m)));
    // Eine Quelle meldet die MAC derzeit an diesem Eintrag, etwa Unraid für seinen Container.
    let reported = |m: &str| e.interfaces.iter().any(|i| i.mac.as_deref() == Some(m) && i.reported);

    let mut reasons = vec![];
    let mut against = vec![];
    let mut level: Option<Level> = None;
    let mut add = |l: Level, why: String| {
        level = level.max(Some(l));
        reasons.push(why);
    };
    let by_ip = |ip: IpAddr| format!("gleiche Adresse {ip}");
    let guest = matches!(e.kind.as_str(), "container" | "vm");
    match r.kind.as_str() {
        "container" => {
            if !matches!(e.kind.as_str(), "container" | "unknown" | "other") || (c.host.is_some() && c.host == Some(e.id)) {
                return None;
            }
            let same_host = c.host.is_some() && e.host == c.host;
            if same_host && e.kind == "container" && (e.name.eq_ignore_ascii_case(name) || e.hostname.as_deref().is_some_and(|h| h.eq_ignore_ascii_case(name))) {
                add(Level::Certain, "gleicher Containername auf demselben Host".into());
            } else if same_host && e.kind == "container" && same(&e.name, &k.norm) {
                add(Level::High, "gleicher Name auf demselben Host, andere Schreibweise".into());
            }
            if e.host.is_none() && c.host.is_some() && same(&e.name, &k.norm) {
                add(Level::Medium, "gleicher Name, Host nicht dokumentiert".into());
            }
            if let Some(m) = mac {
                add(if unique(m) { Level::Certain } else { Level::Medium }, format!("MAC {m} gehört zu diesem Container"));
            }
            if let Some(ip) = shared_ip {
                if (same_host || e.host.is_none()) && similar(&e.name, name) {
                    add(Level::High, format!("ähnlicher Name und {}", by_ip(ip)));
                } else if same_host && e.kind == "container" {
                    add(Level::Medium, format!("{} auf demselben Host, anderer Name", by_ip(ip)));
                }
            }
            if let (Some(a), Some(b)) = (e.host, c.host)
                && a != b
            {
                against.push("anderer Host dokumentiert".into());
            }
        }
        "vm" => {
            if !matches!(e.kind.as_str(), "vm" | "unknown" | "computer" | "server" | "other") {
                return None;
            }
            let equal = same_name || same(&e.name, &k.norm);
            if equal && e.host.is_some() && e.host == c.host {
                add(Level::High, "gleicher Name auf demselben Host".into());
            } else if equal && (e.kind == "vm" || e.host.is_none()) {
                add(Level::Medium, "gleicher Name".into());
            } else if e.kind == "vm" && e.host == c.host && c.host.is_some() && similar(&e.name, name) {
                add(Level::Medium, "ähnlicher Name auf demselben Host".into());
            }
            if let (Some(a), Some(b)) = (e.host, c.host)
                && a != b
            {
                against.push("anderer Host dokumentiert".into());
            }
        }
        "host" => {
            if guest {
                return None;
            }
            if let Some(m) = mac.filter(|m| mac::class(m) == "global") {
                add(if unique(m) { Level::Certain } else { Level::Medium }, format!("gleiche MAC {m}"));
            }
            match shared_ip {
                Some(ip) if same_name => add(Level::High, format!("gleicher Name und {}", by_ip(ip))),
                Some(ip) if e.kind == "server" => add(Level::High, format!("Server mit {}", by_ip(ip))),
                _ if same_name && e.kind == "server" => add(Level::Medium, "gleicher Name".into()),
                _ => {}
            }
        }
        "disk" => {
            if e.kind != "disk" {
                return None;
            }
            let serial = r.extra.get("serial").map(|s| norm(s)).filter(|s| s.len() > 3);
            if let Some(s) = serial {
                if e.custom.values().any(|v| norm(v) == s) {
                    add(Level::Certain, "gleiche Seriennummer".into());
                } else if e.custom.values().map(|v| norm(v)).any(|v| v.len() >= 6 && s.ends_with(&v)) {
                    // Auf dem Etikett fehlt oft der Vorsatz des Herstellers.
                    add(Level::High, "Seriennummer endet gleich".into());
                }
            }
            if let (Some(a), Some(b)) = (e.host, c.host)
                && a != b
            {
                against.push("in einem anderen Host dokumentiert".into());
            }
        }
        "device" => {
            if guest {
                return None;
            }
            if let Some(m) = mac {
                add(if unique(m) { Level::Certain } else { Level::Medium }, format!("gleiche MAC {m}"));
            }
            let gear = NETGEAR.contains(&e.kind.as_str());
            match shared_ip {
                Some(ip) if same_name || gear => add(Level::High, if same_name { format!("gleicher Name und {}", by_ip(ip)) } else { format!("Netzwerkgerät mit {}", by_ip(ip)) }),
                _ if same_name && gear => add(Level::Medium, "gleicher Name".into()),
                _ => {}
            }
        }
        _ => {
            if let Some(m) = mac {
                match mac::class(m) {
                    "global" => add(if unique(m) { Level::Certain } else { Level::Medium }, format!("gleiche MAC {m}")),
                    _ if reported(m) && guest => add(if unique(m) { Level::Certain } else { Level::Medium }, format!("MAC {m} gehört zu diesem Eintrag")),
                    "virtual" if shared_ip.is_some() || same_name => add(Level::High, format!("gleiche MAC {m} mit gleichem Namen oder gleicher Adresse")),
                    "virtual" => add(Level::Medium, format!("gleiche virtuelle MAC {m}")),
                    _ if same_name => add(Level::High, format!("gleiche private MAC {m} und gleicher Name")),
                    _ => add(Level::Medium, format!("gleiche private MAC {m}")),
                }
            }
            match shared_ip {
                Some(ip) if same_name => add(Level::High, format!("gleicher Name und {}", by_ip(ip))),
                // VMs melden keine MAC, die Adresse ist der einzige Anhalt.
                Some(ip) if e.kind == "vm" && r.macs().any(|m| mac::class(m) == "virtual") => add(Level::Medium, format!("virtuelle MAC und {}", by_ip(ip))),
                _ if same_name && same_net => add(Level::Medium, "gleicher Name im selben Netz".into()),
                _ => {}
            }
        }
    }
    let mut level = level?;
    if mac.is_none() && r.kind != "container" && r.kind != "vm" && r.kind != "disk" {
        let globals = |v: Vec<&str>| v.into_iter().filter(|m| mac::class(m) == "global").map(String::from).collect::<HashSet<_>>();
        let (a, b) = (globals(r.macs().collect()), globals(e.interfaces.iter().filter_map(|i| i.mac.as_deref()).collect()));
        if !a.is_empty() && !b.is_empty() && a.is_disjoint(&b) {
            against.push("andere MAC dokumentiert".into());
        }
    }
    if !against.is_empty() {
        level = level.lower()?;
    }
    // Ein zweiter Datensatz derselben Art am selben Eintrag nur mit Beweis.
    if c.taken.contains(&e.id) && level != Level::Certain {
        if r.kind != "client" {
            return None;
        }
        against.push("ist schon mit einem anderen Gerät der Quelle verbunden".into());
        level = Level::Medium;
    }
    Some(Match { entity: e.id, level, reasons, against })
}

/// Trägt die Schnittstelle diese MAC als Merkmal? Dokumentiertes und aktuell Gemeldetes zählt. Eine vergangene zufällige MAC nicht mehr: Docker vergibt sie neu, ältere Versionen sogar aus der Adresse abgeleitet.
fn holds(i: &Interface, m: &str) -> bool {
    i.mac.as_deref() == Some(m) && (i.origin == "manual" || i.reported || mac::class(m) == "global")
}

fn similar(a: &str, b: &str) -> bool {
    let (a, b) = (norm(a), norm(b));
    a == b || (a.len() >= 4 && b.contains(&a)) || (b.len() >= 4 && a.contains(&b))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{model::tests::*, ObsAddr, ObsInterface};

    fn rec(kind: &str, name: &str, mac: Option<&str>, ip: Option<&str>) -> Record {
        let mut r = Record::new(kind, "k");
        r.set("name", name);
        r.interfaces.push(ObsInterface {
            mac: mac.map(Into::into),
            medium: "lan".into(),
            addresses: ip.map(|ip| ObsAddr { ip: ip.into(), scope: "lan".into(), assignment: "unknown".into(), observed: true }).into_iter().collect(),
            ..Default::default()
        });
        r
    }
    fn e(id: Id, kind: &str, name: &str, mac: Option<&str>, ip: Option<&str>) -> Entity {
        let mut x = ent(id, name, vec![iface(mac, ip.map(|i| addr(i, Some(1))).into_iter().collect())]);
        x.kind = kind.into();
        x
    }
    fn d(list: Vec<Entity>, r: &Record, c: &Context) -> Decision {
        decide(&inv(list, vec![net(1, "10.77.1.0/24")]), r, c)
    }
    fn link(x: Decision) -> Option<(Id, Level)> {
        match x {
            Decision::Link(m) => Some((m.entity, m.level)),
            _ => None,
        }
    }
    const M: &str = "00:00:5e:00:53:01";
    const P: &str = "02:00:5e:00:53:01";
    const V: &str = "52:54:00:00:53:01";

    #[test]
    fn disk_by_serial_or_its_end() {
        let mut r = Record::new("disk", "k");
        r.set("name", "disk1").note("serial", "WD-AB12CD34");
        let disk = |id, s: &str| {
            let mut x = ent(id, "Platte", vec![]);
            x.kind = "disk".into();
            x.custom.insert(1, s.into());
            x
        };
        assert_eq!(link(d(vec![disk(1, "wd ab12cd34"), disk(2, "Z9")], &r, &Context::default())), Some((1, Level::Certain)));
        assert_eq!(link(d(vec![disk(1, "AB12CD34"), disk(2, "99999999")], &r, &Context::default())), Some((1, Level::High)));
        assert_eq!(link(d(vec![disk(1, "CD34")], &r, &Context::default())), None);
        assert!(matches!(d(vec![disk(1, "AB12CD34"), disk(2, "AB12CD34")], &r, &Context::default()), Decision::Ask(_)));
    }

    #[test]
    fn container_without_documented_host_is_asked() {
        let r = rec("container", "web", None, None);
        let c = Context { host: Some(9), ..Default::default() };
        assert!(matches!(d(vec![e(1, "container", "Web", None, None)], &r, &c), Decision::Ask(_)));
    }

    #[test]
    fn global_mac_is_certain_unless_shared() {
        let r = rec("client", "anders", Some(M), Some("10.77.1.9"));
        assert_eq!(link(d(vec![e(1, "iot", "Lampe", Some(M), None)], &r, &Context::default())), Some((1, Level::Certain)));
        let x = d(vec![e(1, "iot", "Lampe", Some(M), None), e(2, "iot", "Kopie", Some(M), None)], &r, &Context::default());
        assert!(matches!(x, Decision::Ask(ref l) if l.len() == 2), "{x:?}");
    }

    #[test]
    fn address_alone_never_links() {
        let r = rec("client", "irgendwas", Some(M), Some("10.77.1.5"));
        assert_eq!(d(vec![e(1, "iot", "Lampe", None, Some("10.77.1.5"))], &r, &Context::default()), Decision::Nothing);
    }

    #[test]
    fn name_and_address_is_high_and_contradiction_lowers() {
        let r = rec("client", "Lampe.lan", Some(M), Some("10.77.1.5"));
        assert_eq!(link(d(vec![e(1, "iot", "lampe", None, Some("10.77.1.5"))], &r, &Context::default())), Some((1, Level::High)));
        let x = d(vec![e(1, "iot", "lampe", Some("00:00:5e:00:53:09"), Some("10.77.1.5"))], &r, &Context::default());
        assert!(matches!(x, Decision::Ask(ref l) if l[0].against.len() == 1), "{x:?}");
    }

    #[test]
    fn private_mac() {
        let r = rec("client", "Telefon", Some(P), Some("10.77.1.7"));
        assert_eq!(link(d(vec![e(1, "mobile", "Telefon", Some(P), None)], &r, &Context::default())), Some((1, Level::High)));
        let x = d(vec![e(1, "mobile", "Anderes", Some(P), None)], &r, &Context::default());
        assert!(matches!(x, Decision::Ask(_)));
        // Gewechselte MAC: nur ein Vorschlag, und der auch bei schon verbundenem Eintrag.
        let c = Context { taken: [1].into(), ..Default::default() };
        let x = d(vec![e(1, "mobile", "Telefon", Some("02:00:5e:00:53:99"), Some("10.77.1.8"))], &r, &c);
        assert!(matches!(x, Decision::Ask(ref l) if l[0].against.len() == 1), "{x:?}");
    }

    #[test]
    fn containers() {
        let mut a = e(1, "container", "medien", None, Some("10.77.1.5"));
        a.host = Some(8);
        let mut b = a.clone();
        b.id = 2;
        b.host = Some(9);
        let c = Context { host: Some(8), ..Default::default() };
        assert_eq!(link(d(vec![a.clone(), b.clone()], &rec("container", "medien", None, None), &c)), Some((1, Level::Certain)));
        // Anderer Host: getrennt.
        assert_eq!(d(vec![b], &rec("container", "medien", None, None), &c), Decision::Nothing);
        let mut h = a.clone();
        h.name = "Medien Server".into();
        assert_eq!(link(d(vec![h.clone()], &rec("container", "medien-server", None, None), &c)), Some((1, Level::High)));
        assert_eq!(link(d(vec![h], &rec("container", "medien", None, Some("10.77.1.5")), &c)), Some((1, Level::High)));
        // Gleiche Adresse auf demselben Host mit anderem Namen: nur ein Vorschlag.
        assert!(matches!(d(vec![a], &rec("container", "fotos", None, Some("10.77.1.5")), &c), Decision::Ask(_)));
    }

    #[test]
    fn virtual_machines() {
        let mut a = e(1, "vm", "fenster", None, Some("10.77.1.5"));
        a.host = Some(8);
        let c = Context { host: Some(8), ..Default::default() };
        assert_eq!(link(d(vec![a.clone()], &rec("vm", "Fenster", None, None), &c)), Some((1, Level::High)));
        assert!(matches!(d(vec![a.clone()], &rec("client", "desktop-x", Some(V), Some("10.77.1.5")), &Context::default()), Decision::Ask(_)));
        // Steht die MAC als Beobachtung am Gast, ist sie ein Beweis.
        a.interfaces[0].mac = Some(V.into());
        a.interfaces[0].origin = "sync".into();
        a.interfaces[0].reported = true;
        assert_eq!(link(d(vec![a], &rec("client", "desktop-x", Some(V), None), &Context::default())), Some((1, Level::Certain)));
    }

    #[test]
    fn container_macs_count_while_reported() {
        // Docker 28 und neuer: zufällige, lokal verwaltete MAC an einem macvlan-Container.
        const R: &str = "4e:00:5e:00:53:07";
        let r = rec("client", "", Some(R), Some("10.77.1.7"));
        let guest = |reported: bool, origin: &str| {
            let mut x = e(1, "container", "medien", Some(R), Some("10.77.1.7"));
            (x.interfaces[0].reported, x.interfaces[0].origin) = (reported, origin.into());
            x
        };
        // Unraid meldet sie gerade: eindeutig, auch wenn der Eintrag schon einen alten Client trägt.
        let c = Context { taken: [1].into(), ..Default::default() };
        assert_eq!(link(d(vec![guest(true, "sync")], &r, &c)), Some((1, Level::Certain)));
        // Von Hand dokumentiert und von Unraid bestätigt: ebenso.
        assert_eq!(link(d(vec![guest(true, "manual")], &r, &c)), Some((1, Level::Certain)));
        // Nur noch zuletzt gesehen: kein Merkmal mehr, die Adresse allein auch nicht.
        assert_eq!(d(vec![guest(false, "sync")], &r, &c), Decision::Nothing);
        // Eine vergangene MAC an einem anderen Eintrag macht die aktuelle nicht mehrdeutig.
        let mut old = guest(false, "sync");
        old.id = 2;
        assert_eq!(link(d(vec![guest(true, "sync"), old], &r, &c)), Some((1, Level::Certain)));
    }

    #[test]
    fn decisions_are_remembered() {
        let r = rec("client", "Lampe", Some(M), Some("10.77.1.5"));
        let c = Context { separate: [1].into(), ..Default::default() };
        assert_eq!(d(vec![e(1, "iot", "Lampe", Some(M), Some("10.77.1.5"))], &r, &c), Decision::Nothing);
        let c = Context { chosen: Some(1), ..Default::default() };
        assert_eq!(link(d(vec![e(1, "server", "ganz anders", None, None)], &rec("host", "x", None, None), &c)), Some((1, Level::Certain)));
    }

    #[test]
    fn hosts_and_devices() {
        let r = rec("host", "atlas", Some(M), Some("10.77.1.2"));
        assert_eq!(link(d(vec![e(1, "server", "atlas", None, Some("10.77.1.2"))], &r, &Context::default())), Some((1, Level::High)));
        assert_eq!(link(d(vec![e(1, "server", "Speicher", Some(M), None)], &r, &Context::default())), Some((1, Level::Certain)));
        let r = rec("device", "Funk", Some(M), Some("10.77.1.3"));
        assert_eq!(link(d(vec![e(1, "ap", "AP Diele", None, Some("10.77.1.3"))], &r, &Context::default())), Some((1, Level::High)));
    }
}
