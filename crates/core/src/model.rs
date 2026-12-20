//! Der Bestand als Momentaufnahme im Speicher.
use crate::{ip, text, Cidr};
use serde::Serialize;
use std::{collections::{BTreeMap, HashMap, HashSet}, net::IpAddr};

pub type Id = i64;

/// Objektarten mit Anzeigename.
pub const KINDS: [(&str, &str); 14] = [
    ("gateway", "Gateway"),
    ("switch", "Switch"),
    ("ap", "Access Point"),
    ("server", "Server"),
    ("vm", "VM"),
    ("container", "Container"),
    ("computer", "Computer"),
    ("mobile", "Mobilgerät"),
    ("iot", "IoT"),
    ("media", "Medien"),
    ("printer", "Drucker"),
    ("disk", "Disk"),
    ("other", "Sonstiges"),
    ("unknown", "Unbekannt"),
];
pub const MEDIA: [&str; 4] = ["lan", "wifi", "virtual", "other"];
pub const ASSIGNMENTS: [&str; 3] = ["static", "dhcp", "unknown"];
/// `host_shared` und `docker_internal` zählen nicht als eigener Anspruch im Netz.
pub const SCOPES: [&str; 3] = ["lan", "docker_internal", "host_shared"];
/// Zustand einer Adresse. Bedeutung: docs/DATA_MODEL.md#adressen.
pub mod state {
    /// Die Quelle meldet sie in ihrem aktuellen Stand.
    pub const OBSERVED: &str = "observed";
    /// Zuletzt gesehen: der Datensatz fehlt in der Quelle.
    pub const HISTORICAL: &str = "historical";
    /// In der Quelle fest eingetragen, aber nicht in Betrieb, etwa bei einem gestoppten Container.
    pub const CONFIGURED: &str = "configured";
    /// Von Hand dokumentiert.
    pub const DOCUMENTED: &str = "documented";
}
pub const SOURCES: [(&str, &str); 4] = [("unifi", "UniFi"), ("unraid", "Unraid"), ("docker", "Docker"), ("manual", "Manuell")];

pub fn kind_name(kind: &str) -> &'static str {
    KINDS.iter().find(|k| k.0 == kind).map_or("Unbekannt", |k| k.1)
}

pub fn source_name(source: &str) -> &str {
    SOURCES.iter().find(|s| s.0 == source).map_or(source, |s| s.1)
}

#[derive(Serialize, Clone, Debug)]
pub struct Address {
    pub id: Id,
    pub ip: IpAddr,
    pub network: Option<Id>,
    /// Netz automatisch aus der Adresse bestimmt.
    pub network_auto: bool,
    pub scope: String,
    pub assignment: String,
    pub state: String,
    /// `manual` oder `sync`
    pub origin: String,
    /// Dokumentiert, aber das Gerät meldet sich mit einer anderen Adresse im selben Netz.
    pub deviates: bool,
    /// Quelle der Beobachtung, etwa `unifi`.
    pub source: Option<String>,
    pub first_seen: Option<i64>,
    pub last_seen: Option<i64>,
}

#[derive(Serialize, Clone, Debug)]
pub struct Interface {
    pub id: Id,
    pub name: Option<String>,
    pub mac: Option<String>,
    pub mac_class: Option<&'static str>,
    pub medium: String,
    pub uplink: Option<Id>,
    pub uplink_detail: Option<String>,
    pub origin: String,
    /// Eine Quelle meldet diese Schnittstelle in ihrem aktuellen Stand.
    pub reported: bool,
    pub addresses: Vec<Address>,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct Entity {
    pub id: Id,
    pub kind: String,
    pub name: String,
    pub category: Option<Id>,
    pub host: Option<Id>,
    pub hostname: Option<String>,
    pub vendor: Option<String>,
    pub model: Option<String>,
    pub os: Option<String>,
    pub location: Option<String>,
    pub description: Option<String>,
    pub url: Option<String>,
    pub image: Option<String>,
    pub netmode: Option<String>,
    pub ports: Option<String>,
    pub bay: Option<String>,
    pub disk_media: Option<String>,
    pub disk_size: Option<String>,
    pub disk_rpm: Option<String>,
    pub disk_cache: Option<String>,
    pub disk_interface: Option<String>,
    pub disk_serial: Option<String>,
    pub disk_firmware: Option<String>,
    pub disk_fw_update: Option<String>,
    pub disk_made: Option<String>,
    pub disk_bought: Option<String>,
    pub status: String,
    pub first_seen: Option<i64>,
    pub last_seen: Option<i64>,
    pub created_at: i64,
    pub archived_at: Option<i64>,
    pub sources: Vec<String>,
    /// Felder mit manuellem Wert, der eine Quelle verdeckt.
    pub overridden: Vec<String>,
    pub tags: Vec<Id>,
    pub custom: BTreeMap<Id, String>,
    pub interfaces: Vec<Interface>,
}

impl Entity {
    /// Erste aktuelle Adresse, sonst die erste überhaupt.
    pub fn main_address(&self) -> Option<&Address> {
        self.addresses().find(|a| a.state != state::HISTORICAL).or_else(|| self.addresses().next())
    }
    pub fn addresses(&self) -> impl Iterator<Item = &Address> {
        self.interfaces.iter().flat_map(|i| &i.addresses)
    }
    pub fn is_documented_only(&self) -> bool {
        self.last_seen.is_none()
    }
    pub fn status_name(&self) -> &'static str {
        if self.archived_at.is_some() {
            return "archiviert";
        }
        let guest = matches!(self.kind.as_str(), "container" | "vm");
        match self.status.as_str() {
            "online" if guest => "läuft",
            "online" => "online",
            "stopped" => "gestoppt",
            "offline" => "offline",
            "unseen" => "nicht beobachtet",
            "unclear" => "unklar",
            _ => "nur dokumentiert",
        }
    }
}

#[derive(Serialize, Clone, Debug)]
pub struct Range {
    pub id: Id,
    pub from: IpAddr,
    pub to: IpAddr,
    #[serde(rename = "type")]
    pub kind: String,
    pub label: Option<String>,
    pub color: Option<u8>,
}

impl Range {
    pub fn contains(&self, ip: IpAddr) -> bool {
        ip.is_ipv4() == self.from.is_ipv4() && (ip::to_num(self.from)..=ip::to_num(self.to)).contains(&ip::to_num(ip))
    }
}

#[derive(Serialize, Clone, Debug)]
pub struct Network {
    pub id: Id,
    pub domain: String,
    pub cidr: Cidr,
    pub vlan: Option<i64>,
    pub name: String,
    pub description: Option<String>,
    pub gateway: Option<IpAddr>,
    pub origin: String,
    pub ranges: Vec<Range>,
}

#[derive(Serialize, Clone, Debug)]
pub struct Category {
    pub id: Id,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<u8>,
}

pub type Tag = Category;

#[derive(Serialize, Clone, Debug)]
pub struct CustomField {
    pub id: Id,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub options: Vec<String>,
}

/// Art eines Befunds zu einer mehrfach beanspruchten Adresse, die ernsteste zuerst. Regeln: docs/SYNCHRONIZATION.md#ip-konflikte.
#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "snake_case")]
pub enum ConflictKind {
    /// Verschiedene Geräte nutzen die Adresse im selben Zeitraum.
    Current,
    /// Von Hand bei zwei Einträgen dokumentiert.
    Documented,
    /// Ein Widerspruch, der zum Konflikt werden kann, aber keine gleichzeitige Nutzung belegt.
    Potential,
    /// Dieselbe MAC mit derselben Adresse an zwei Einträgen: vermutlich doppelt erfasst.
    Duplicate,
}

/// Ein Anspruch auf die Adresse, auch ein vergangener.
#[derive(Serialize, Clone, Debug)]
pub struct Claim {
    pub entity: Id,
    pub mac: Option<String>,
    pub state: String,
    pub assignment: String,
    pub source: Option<String>,
    pub first_seen: Option<i64>,
    pub last_seen: Option<i64>,
}

#[derive(Serialize, Clone, Debug)]
pub struct Conflict {
    pub network: Id,
    pub ip: IpAddr,
    pub kind: ConflictKind,
    /// Warum, in einem Satz.
    pub reason: &'static str,
    /// Die widersprechenden Einträge.
    pub entities: Vec<Id>,
    /// Alle Ansprüche auf die Adresse, vergangene eingeschlossen.
    pub claims: Vec<Claim>,
}

impl Conflict {
    /// Belegt ein Problem und wird rot gezeigt. Die übrigen sind Hinweise zum Prüfen.
    pub fn is_error(&self) -> bool {
        matches!(self.kind, ConflictKind::Current | ConflictKind::Documented)
    }
}

/// Unveränderlicher Stand aller Daten, aus dem Listen, Karten und Suche gerechnet werden.
#[derive(Default, Debug)]
pub struct Inventory {
    pub entities: Vec<Entity>,
    pub networks: Vec<Network>,
    pub categories: Vec<Category>,
    pub tags: Vec<Tag>,
    pub fields: Vec<CustomField>,
    by_id: HashMap<Id, usize>,
    net_by_id: HashMap<Id, usize>,
    conflicts: Vec<Conflict>,
    in_conflict: HashSet<Id>,
}

/// Zeitstempel unveränderter Datensätze werden höchstens so oft geschrieben.
pub const FLUSH_MS: i64 = 15 * 60_000;

/// Höchster Abstand zweier Bestätigungen, die noch als gleichzeitig gelten: ein Abgleichintervall plus die Verzögerung beim Schreiben der Zeitstempel, plus eine Minute Spielraum.
pub fn conflict_window(interval_min: i64) -> i64 {
    interval_min.max(1) * 60_000 + FLUSH_MS + 60_000
}

impl Inventory {
    /// `window` aus [`conflict_window`] für das längste Abgleichintervall, `now` der Zeitpunkt der Berechnung.
    pub fn new(entities: Vec<Entity>, mut networks: Vec<Network>, categories: Vec<Category>, tags: Vec<Tag>, fields: Vec<CustomField>, window: i64, now: i64) -> Self {
        networks.sort_by_key(|n| (n.vlan.unwrap_or(i64::MAX), n.cidr.is_v4() as u8 ^ 1, n.cidr.first(), n.cidr.prefix()));
        let by_id = entities.iter().enumerate().map(|(i, e)| (e.id, i)).collect();
        let net_by_id = networks.iter().enumerate().map(|(i, n)| (n.id, i)).collect();
        let mut inv = Self { entities, networks, categories, tags, fields, by_id, net_by_id, ..Default::default() };
        inv.conflicts = inv.find_conflicts(window, now);
        inv.in_conflict = inv.conflicts.iter().filter(|c| c.is_error()).flat_map(|c| c.entities.iter().copied()).collect();
        inv
    }
    pub fn entity(&self, id: Id) -> Option<&Entity> {
        self.by_id.get(&id).map(|i| &self.entities[*i])
    }
    pub fn network(&self, id: Id) -> Option<&Network> {
        self.net_by_id.get(&id).map(|i| &self.networks[*i])
    }
    pub fn category_name(&self, id: Option<Id>) -> Option<&str> {
        self.categories.iter().find(|c| Some(c.id) == id).map(|c| c.name.as_str())
    }
    pub fn tag_name(&self, id: Id) -> Option<&str> {
        self.tags.iter().find(|c| c.id == id).map(|c| c.name.as_str())
    }
    pub fn conflicts(&self) -> &[Conflict] {
        &self.conflicts
    }
    /// Beteiligt an einem Konflikt, nicht nur an einem Hinweis.
    pub fn in_conflict(&self, id: Id) -> bool {
        self.in_conflict.contains(&id)
    }
    pub fn children(&self, id: Id) -> impl Iterator<Item = &Entity> {
        self.entities.iter().filter(move |e| e.host == Some(id))
    }
    /// Alle Adressen eines Netzes, nach Adresse geordnet.
    pub fn members(&self, net: Id) -> Vec<(&Entity, &Interface, &Address)> {
        let mut v: Vec<_> = self
            .entities
            .iter()
            .flat_map(|e| e.interfaces.iter().flat_map(move |i| i.addresses.iter().map(move |a| (e, i, a))))
            .filter(|(_, _, a)| a.network == Some(net) && a.scope != "host_shared")
            .collect();
        v.sort_by(|x, y| ip::order(x.2.ip).cmp(&ip::order(y.2.ip)).then_with(|| text::sort_key(&x.0.name).cmp(&text::sort_key(&y.0.name))));
        v
    }
    pub fn member_count(&self, net: Id) -> usize {
        self.entities.iter().flat_map(Entity::addresses).filter(|a| a.network == Some(net) && a.scope != "host_shared").count()
    }

    /// Verschiedene Einträge beanspruchen dieselbe Adresse im selben Netz.
    fn find_conflicts(&self, window: i64, now: i64) -> Vec<Conflict> {
        let mut claims: HashMap<(Id, IpAddr), Vec<Claim>> = HashMap::new();
        for e in self.entities.iter().filter(|e| e.archived_at.is_none()) {
            for i in &e.interfaces {
                for a in i.addresses.iter().filter(|a| a.scope == "lan") {
                    if let Some(n) = a.network {
                        let c = Claim { entity: e.id, mac: i.mac.clone(), state: a.state.clone(), assignment: a.assignment.clone(), source: a.source.clone(), first_seen: a.first_seen, last_seen: a.last_seen };
                        let list = claims.entry((n, a.ip)).or_default();
                        // LAN und WLAN eines Geräts mit derselben Adresse: ein Anspruch genügt.
                        if !list.iter().any(|x| x.entity == c.entity && x.mac == c.mac && x.state == c.state) {
                            list.push(c);
                        }
                    }
                }
            }
        }
        let mut out: Vec<Conflict> = claims
            .into_iter()
            .filter(|(_, c)| c.len() > 1)
            .filter_map(|((network, ip), c)| {
                let found: Vec<(ConflictKind, &'static str, Id, Id)> = c.iter().enumerate().flat_map(|(n, x)| c[n + 1..].iter().filter_map(move |y| judge(x, y, window, now).map(|(k, r)| (k, r, x.entity, y.entity)))).collect();
                let &(kind, reason, ..) = found.iter().min_by_key(|f| f.0)?;
                let mut entities: Vec<Id> = found.iter().filter(|f| f.0 == kind).flat_map(|f| [f.2, f.3]).collect();
                entities.sort_unstable();
                entities.dedup();
                Some(Conflict { network, ip, kind, reason, entities, claims: c })
            })
            .collect();
        out.sort_by_key(|c| (c.network, ip::order(c.ip)));
        out
    }
}

/// Bewertet zwei Ansprüche auf dieselbe Adresse. Vergangene Beobachtungen widersprechen nichts.
fn judge(x: &Claim, y: &Claim, window: i64, now: i64) -> Option<(ConflictKind, &'static str)> {
    use state::*;
    if x.entity == y.entity || x.state == HISTORICAL || y.state == HISTORICAL {
        return None;
    }
    let same_mac = x.mac.is_some() && x.mac == y.mac;
    let pair = |a: &str, b: &str| (x.state == a && y.state == b) || (x.state == b && y.state == a);
    if pair(OBSERVED, OBSERVED) {
        return match (x.last_seen, y.last_seen) {
            _ if same_mac => Some((ConflictKind::Duplicate, "Dieselbe MAC mit dieser Adresse steht an zwei Einträgen. Vermutlich ist ein Gerät doppelt erfasst.")),
            // Ohne MAC ist nicht zu unterscheiden, ob es dasselbe Gerät ist, etwa bei ipvlan.
            _ if x.mac.is_none() || y.mac.is_none() => None,
            // Beide in letzter Zeit bestätigt, damit auch nah beieinander.
            (Some(a), Some(b)) if a.min(b) >= now - window => Some((ConflictKind::Current, "Die Adresse wird derzeit bei zwei Geräten mit verschiedenen MAC-Adressen beobachtet.")),
            _ => Some((ConflictKind::Potential, "Beide wurden beobachtet, aber nicht beide in letzter Zeit bestätigt. Eine Quelle ist vermutlich nicht aktuell, etwa weil ihr Abgleich scheitert.")),
        };
    }
    if same_mac {
        return None;
    }
    if pair(OBSERVED, CONFIGURED) {
        return Some((ConflictKind::Potential, "Bei einem Gerät fest eingetragen und bei einem anderen beobachtet."));
    }
    if pair(OBSERVED, DOCUMENTED) {
        let doc = if x.state == DOCUMENTED { x } else { y };
        return (doc.assignment == "static").then_some((ConflictKind::Potential, "Von Hand als feste Adresse dokumentiert und bei einem anderen Gerät beobachtet."));
    }
    if pair(DOCUMENTED, DOCUMENTED) {
        return Some((ConflictKind::Documented, "Die Adresse ist bei zwei Einträgen von Hand dokumentiert."));
    }
    // Fest eingetragen bei zwei Geräten: spätestens beim Start beider ein Konflikt.
    Some((ConflictKind::Potential, "Die Adresse ist bei zwei Geräten fest eingetragen."))
}

/// Beobachtete Schnittstellen an die dokumentierten legen. Manuelle Angaben bleiben, Beobachtung ergänzt.
pub fn combine(manual: Vec<Interface>, mut sync: Vec<Interface>) -> Vec<Interface> {
    let mut out = manual;
    // Aktuelles zuerst, damit eine dokumentierte Schnittstelle ohne MAC die aktuelle bekommt.
    sync.sort_by_key(|i| !i.reported);
    for s in sync {
        let ip = |i: &Interface| i.addresses.iter().any(|a| s.addresses.iter().any(|b| a.ip == b.ip && a.scope == b.scope));
        let at = out
            .iter()
            .position(|m| m.origin == "manual" && m.mac.is_some() && m.mac == s.mac)
            // Ohne dokumentierte MAC zählt die dokumentierte Adresse dieses Eintrags. Nur Aktuelles, sonst stünde eine vergangene MAC als dokumentierte da.
            .or_else(|| out.iter().position(|m| s.reported && m.origin == "manual" && (m.mac.is_none() || s.mac.is_none()) && ip(m)))
            // Eine leere dokumentierte Schnittstelle gleichen Namens.
            .or_else(|| out.iter().position(|m| s.reported && m.origin == "manual" && m.name.is_some() && m.name == s.name && (m.mac.is_none() || s.mac.is_none())));
        let Some(m) = at.map(|i| &mut out[i]) else {
            out.push(s);
            continue;
        };
        // Gemeldet ist die MAC der Schnittstelle nur, wenn die Quelle dieselbe meldet.
        m.reported |= s.reported && s.mac.is_some() && (m.mac.is_none() || m.mac == s.mac);
        if m.mac.is_none() {
            m.mac = s.mac;
            m.mac_class = s.mac_class;
        }
        m.name = m.name.take().or(s.name);
        if m.uplink.is_none() {
            m.uplink = s.uplink;
        }
        for b in s.addresses {
            match m.addresses.iter_mut().find(|a| a.ip == b.ip) {
                Some(a) => {
                    // Eine vergangene Beobachtung überschreibt keine aktuelle.
                    if a.state != state::OBSERVED || b.state == state::OBSERVED {
                        a.first_seen = b.first_seen;
                        a.last_seen = b.last_seen;
                        if b.state == state::OBSERVED {
                            a.state = b.state;
                            a.source = b.source;
                        }
                    }
                    if a.assignment == "unknown" {
                        a.assignment = b.assignment;
                    }
                }
                None => m.addresses.push(b),
            }
        }
    }
    for i in &mut out {
        let seen: Vec<(Option<Id>, bool)> = i.addresses.iter().filter(|a| a.state == state::OBSERVED && a.scope == "lan").map(|a| (a.network, a.ip.is_ipv4())).collect();
        for a in i.addresses.iter_mut().filter(|a| a.scope == "lan") {
            a.deviates = a.state == state::DOCUMENTED && a.network.is_some() && seen.contains(&(a.network, a.ip.is_ipv4()));
        }
    }
    out
}

/// Passendes Netz für eine Adresse: das engste. Mehrdeutig über Umgebungen hinweg ergibt `None`.
pub fn locate(networks: &[(Id, String, Cidr)], ip: IpAddr) -> Option<Id> {
    let hits: Vec<_> = networks.iter().filter(|n| n.2.contains(ip)).collect();
    let best = hits.iter().map(|n| n.2.prefix()).max()?;
    let mut top = hits.iter().filter(|n| n.2.prefix() == best);
    let first = top.next()?;
    if top.next().is_some() || hits.iter().any(|n| n.1 != first.1) { None } else { Some(first.0) }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn addr(ip: &str, net: Option<Id>) -> Address {
        Address { id: 0, ip: ip.parse().unwrap(), network: net, network_auto: true, scope: "lan".into(), assignment: "static".into(), state: "documented".into(), origin: "manual".into(), deviates: false, source: None, first_seen: None, last_seen: None }
    }
    pub fn iface(mac: Option<&str>, a: Vec<Address>) -> Interface {
        Interface { id: 0, name: None, mac: mac.map(Into::into), mac_class: None, medium: "lan".into(), uplink: None, uplink_detail: None, origin: "manual".into(), reported: false, addresses: a }
    }
    pub fn ent(id: Id, name: &str, ifs: Vec<Interface>) -> Entity {
        Entity { id, name: name.into(), kind: "server".into(), status: "documented".into(), sources: vec!["manual".into()], interfaces: ifs, ..Default::default() }
    }
    pub fn net(id: Id, cidr: &str) -> Network {
        Network { id, domain: "default".into(), cidr: cidr.parse().unwrap(), vlan: Some(id), name: format!("Netz {id}"), description: None, gateway: None, origin: "manual".into(), ranges: vec![] }
    }
    pub fn inv(e: Vec<Entity>, n: Vec<Network>) -> Inventory {
        // Jetzt ist die jüngste Beobachtung.
        let now = e.iter().flat_map(Entity::addresses).filter_map(|a| a.last_seen).max().unwrap_or(0);
        Inventory::new(e, n, vec![], vec![], vec![], conflict_window(5), now)
    }

    #[test]
    fn documented_duplicate_is_conflict() {
        let i = inv(
            vec![ent(1, "a", vec![iface(None, vec![addr("10.77.1.5", Some(1))])]), ent(2, "b", vec![iface(None, vec![addr("10.77.1.5", Some(1))])])],
            vec![net(1, "10.77.1.0/24")],
        );
        assert_eq!(i.conflicts().len(), 1);
        assert!(i.in_conflict(1) && i.in_conflict(2));
    }

    #[test]
    fn no_conflict() {
        let shared = |mut a: Address| {
            a.scope = "host_shared".into();
            a
        };
        let m = Some("00:00:5e:00:53:01");
        let mut old = ent(4, "alt", vec![iface(None, vec![addr("10.77.1.9", Some(1))])]);
        old.archived_at = Some(1);
        let i = inv(
            vec![
                // LAN und WLAN eines Geräts
                ent(1, "a", vec![iface(None, vec![addr("10.77.1.5", Some(1))]), iface(None, vec![addr("10.77.1.5", Some(1))])]),
                // Adresse des Hosts, gemeinsam genutzt
                ent(2, "ct", vec![iface(None, vec![shared(addr("10.77.1.5", Some(1)))])]),
                // gleiche MAC (ipvlan)
                ent(5, "x", vec![iface(m, vec![addr("10.77.1.8", Some(1))])]),
                ent(6, "y", vec![iface(m, vec![addr("10.77.1.8", Some(1))])]),
                // archiviert
                ent(3, "neu", vec![iface(None, vec![addr("10.77.1.9", Some(1))])]),
                old,
                // gleiche Adresse in anderem Netz
                ent(7, "z", vec![iface(None, vec![addr("10.77.1.5", Some(2))])]),
            ],
            vec![net(1, "10.77.1.0/24"), net(2, "10.77.1.0/24")],
        );
        assert!(i.conflicts().is_empty(), "{:?}", i.conflicts());
    }

    fn claim(id: Id, mac: Option<&str>, state: &str, seen: Option<i64>) -> Entity {
        let mut a = addr("10.77.1.5", Some(1));
        (a.state, a.last_seen) = (state.into(), seen);
        ent(id, &format!("e{id}"), vec![iface(mac, vec![a])])
    }
    fn kinds(e: Vec<Entity>) -> Vec<(ConflictKind, Vec<Id>)> {
        inv(e, vec![net(1, "10.77.1.0/24")]).conflicts().iter().map(|c| (c.kind, c.entities.clone())).collect()
    }
    const A: Option<&str> = Some("00:00:5e:00:53:01");
    const B: Option<&str> = Some("00:00:5e:00:53:02");
    const DAY: i64 = 24 * 3600 * 1000;

    #[test]
    fn current_conflict_needs_overlap() {
        let w = conflict_window(5);
        // Gleichzeitig bestätigt: Konflikt, auch Tage nach dem Ereignis zählt nur der Abstand der Bestätigungen.
        assert_eq!(kinds(vec![claim(1, A, "observed", Some(10 * DAY)), claim(2, B, "observed", Some(10 * DAY + w))]), [(ConflictKind::Current, vec![1, 2])]);
        let i = inv(vec![claim(1, A, "observed", Some(0)), claim(2, B, "observed", Some(60_000))], vec![net(1, "10.77.1.0/24")]);
        assert!(i.in_conflict(1) && i.conflicts()[0].is_error());
        // Eine Quelle hat lange nicht bestätigt, etwa weil ihr Abgleich scheitert: nur ein Hinweis.
        assert_eq!(kinds(vec![claim(1, A, "observed", Some(0)), claim(2, B, "observed", Some(w + 1))]), [(ConflictKind::Potential, vec![1, 2])]);
        assert!(!inv(vec![claim(1, A, "observed", Some(0)), claim(2, B, "observed", Some(DAY))], vec![net(1, "10.77.1.0/24")]).in_conflict(1));
        // Ein längeres Abgleichintervall verlängert das Fenster.
        let long = |now| Inventory::new(vec![claim(1, A, "observed", Some(0)), claim(2, B, "observed", Some(DAY))], vec![net(1, "10.77.1.0/24")], vec![], vec![], vec![], conflict_window(24 * 60), now);
        assert_eq!(long(DAY).conflicts()[0].kind, ConflictKind::Current);
        // Bestätigt keine Quelle mehr, etwa weil beide Abgleiche scheitern, bleibt nur ein Hinweis.
        let w = conflict_window(5);
        let stale = Inventory::new(vec![claim(1, A, "observed", Some(0)), claim(2, B, "observed", Some(60_000))], vec![net(1, "10.77.1.0/24")], vec![], vec![], vec![], w, 10 * DAY);
        assert_eq!(stale.conflicts()[0].kind, ConflictKind::Potential);
    }

    #[test]
    fn past_observations_never_conflict() {
        // Zwei alte Beobachtungen nah beieinander, beide verschwunden.
        assert!(kinds(vec![claim(1, A, "historical", Some(0)), claim(2, B, "historical", Some(60_000))]).is_empty());
        // Ein Gerät hatte die Adresse, ein anderes hat sie jetzt: regulärer Wechsel.
        let k = inv(vec![claim(1, A, "historical", Some(DAY)), claim(2, B, "observed", Some(DAY + 1))], vec![net(1, "10.77.1.0/24")]);
        assert!(k.conflicts().is_empty());
        // Vergangenes bleibt beim echten Konflikt als Zusammenhang sichtbar.
        let k = inv(vec![claim(1, A, "observed", Some(DAY)), claim(2, B, "observed", Some(DAY)), claim(3, Some("00:00:5e:00:53:03"), "historical", Some(0))], vec![net(1, "10.77.1.0/24")]);
        assert_eq!((k.conflicts()[0].entities.clone(), k.conflicts()[0].claims.len()), (vec![1, 2], 3));
    }

    #[test]
    fn other_findings() {
        let mut stat = claim(2, None, "documented", None);
        stat.interfaces[0].addresses[0].assignment = "static".into();
        let mut dyn_ = stat.clone();
        dyn_.interfaces[0].addresses[0].assignment = "dhcp".into();
        let cases = [
            // Gleiche MAC an zwei Einträgen: doppelt erfasst, kein Adresskonflikt.
            (vec![claim(1, A, "observed", Some(0)), claim(2, A, "observed", Some(0))], Some(ConflictKind::Duplicate)),
            // Ohne MAC nicht unterscheidbar.
            (vec![claim(1, A, "observed", Some(0)), claim(2, None, "observed", Some(0))], None),
            // Fest eingetragen bei einem gestoppten Container, beobachtet bei einem anderen Gerät.
            (vec![claim(1, A, "observed", Some(0)), claim(2, B, "configured", None)], Some(ConflictKind::Potential)),
            (vec![claim(1, A, "configured", None), claim(2, B, "configured", None)], Some(ConflictKind::Potential)),
            // Von Hand fest dokumentiert, aber von einem anderen Gerät genutzt. Eine dokumentierte DHCP-Adresse widerspricht nichts.
            (vec![claim(1, A, "observed", Some(0)), stat], Some(ConflictKind::Potential)),
            (vec![claim(1, A, "observed", Some(0)), dyn_], None),
            (vec![claim(1, None, "documented", None), claim(2, None, "documented", None)], Some(ConflictKind::Documented)),
        ];
        for (n, (e, want)) in cases.into_iter().enumerate() {
            assert_eq!(kinds(e).first().map(|k| k.0), want, "Fall {n}");
        }
        // Hinweise färben weder Gerät noch Karte rot.
        let i = inv(vec![claim(1, A, "observed", Some(0)), claim(2, A, "observed", Some(0))], vec![net(1, "10.77.1.0/24")]);
        assert!(!i.in_conflict(1) && !i.conflicts()[0].is_error());
    }

    #[test]
    fn combining_keeps_manual_values() {
        let sync = |mac: Option<&str>, ips: &[&str]| {
            let a = ips
                .iter()
                .map(|ip| {
                    let mut a = addr(ip, Some(1));
                    (a.state, a.origin, a.assignment, a.last_seen) = ("observed".into(), "sync".into(), "unknown".into(), Some(9));
                    a
                })
                .collect();
            let mut i = iface(mac, a);
            (i.origin, i.reported) = ("sync".into(), true);
            i.uplink = Some(7);
            i
        };
        let m = "00:00:5e:00:53:01";
        // Über die MAC: andere Adresse ist eine Abweichung, beide bleiben sichtbar.
        let c = combine(vec![iface(Some(m), vec![addr("10.77.1.5", Some(1))])], vec![sync(Some(m), &["10.77.1.9"])]);
        assert_eq!((c.len(), c[0].addresses.len(), c[0].addresses[0].deviates, c[0].uplink), (1, 2, true, Some(7)));
        // Über die Adresse, MAC wird ergänzt.
        let c = combine(vec![iface(None, vec![addr("10.77.1.5", Some(1))])], vec![sync(Some(m), &["10.77.1.5"])]);
        assert_eq!((c.len(), c[0].mac.as_deref(), c[0].addresses[0].state.as_str(), c[0].addresses[0].assignment.as_str()), (1, Some(m), "observed", "static"));
        assert!(!c[0].addresses[0].deviates);
        // Andere MAC mit gleicher Adresse bleibt getrennt.
        let c = combine(vec![iface(Some("00:00:5e:00:53:02"), vec![addr("10.77.1.5", Some(1))])], vec![sync(Some(m), &["10.77.1.5"])]);
        assert_eq!(c.len(), 2);
        assert_eq!(combine(vec![], vec![sync(None, &[]), sync(Some(m), &[])]).len(), 2);
        // Eine vergangene MAC wird nicht zur dokumentierten, und eine fremde gilt nicht als gemeldet.
        let mut past = sync(Some(m), &["10.77.1.5"]);
        past.reported = false;
        let c = combine(vec![iface(None, vec![addr("10.77.1.5", Some(1))])], vec![past]);
        assert_eq!((c.len(), c[0].mac.as_deref()), (2, None));
        let c = combine(vec![iface(Some("02:00:5e:00:53:09"), vec![addr("10.77.1.5", Some(1))])], vec![sync(None, &["10.77.1.5"])]);
        assert!(!c[0].reported);
    }

    #[test]
    fn locate_network() {
        let n = |id, d: &str, c: &str| (id, d.to_string(), c.parse().unwrap());
        let nets = [n(1, "a", "10.77.0.0/16"), n(2, "a", "10.77.1.0/24")];
        assert_eq!(locate(&nets, "10.77.1.5".parse().unwrap()), Some(2));
        assert_eq!(locate(&nets, "10.77.2.5".parse().unwrap()), Some(1));
        assert_eq!(locate(&nets, "10.78.2.5".parse().unwrap()), None);
        let two = [n(1, "a", "10.77.1.0/24"), n(2, "b", "10.77.1.0/24")];
        assert_eq!(locate(&two, "10.77.1.5".parse().unwrap()), None);
    }
}
