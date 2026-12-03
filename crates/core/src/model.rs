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
pub const SOURCES: [(&str, &str); 4] = [("unifi", "UniFi"), ("unraid", "Unraid"), ("docker", "Docker"), ("manual", "Manuell")];

pub fn kind_name(kind: &str) -> &'static str {
    KINDS.iter().find(|k| k.0 == kind).map_or("Unbekannt", |k| k.1)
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
    pub fn main_address(&self) -> Option<&Address> {
        self.addresses().next()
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

#[derive(Serialize, Clone, Debug)]
pub struct Conflict {
    pub network: Id,
    pub ip: IpAddr,
    pub entities: Vec<Id>,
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

/// Zeitraum, in dem zwei Ansprüche auf dieselbe Adresse als gleichzeitig gelten.
const CONFLICT_WINDOW_MS: i64 = 24 * 3600 * 1000;

impl Inventory {
    pub fn new(entities: Vec<Entity>, mut networks: Vec<Network>, categories: Vec<Category>, tags: Vec<Tag>, fields: Vec<CustomField>) -> Self {
        networks.sort_by_key(|n| (n.vlan.unwrap_or(i64::MAX), n.cidr.is_v4() as u8 ^ 1, n.cidr.first(), n.cidr.prefix()));
        let by_id = entities.iter().enumerate().map(|(i, e)| (e.id, i)).collect();
        let net_by_id = networks.iter().enumerate().map(|(i, n)| (n.id, i)).collect();
        let mut inv = Self { entities, networks, categories, tags, fields, by_id, net_by_id, ..Default::default() };
        inv.conflicts = inv.find_conflicts();
        inv.in_conflict = inv.conflicts.iter().flat_map(|c| c.entities.iter().copied()).collect();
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

    /// Zwei verschiedene Einträge beanspruchen dieselbe Adresse im selben Netz.
    fn find_conflicts(&self) -> Vec<Conflict> {
        type Claim<'a> = (Id, Option<&'a str>, &'a str, Option<i64>);
        let mut claims: HashMap<(Id, IpAddr), Vec<Claim>> = HashMap::new();
        for e in self.entities.iter().filter(|e| e.archived_at.is_none()) {
            for i in &e.interfaces {
                for a in i.addresses.iter().filter(|a| a.scope == "lan") {
                    if let Some(n) = a.network {
                        claims.entry((n, a.ip)).or_default().push((e.id, i.mac.as_deref(), &a.state, a.last_seen));
                    }
                }
            }
        }
        let clash = |x: &Claim, y: &Claim| {
            if x.0 == y.0 || (x.1.is_some() && x.1 == y.1) {
                return false;
            }
            match (x.2, y.2, x.3, y.3) {
                ("observed", "observed", Some(a), Some(b)) => x.1.is_some() && y.1.is_some() && (a - b).abs() <= CONFLICT_WINDOW_MS,
                // Beide nur dokumentiert: Widerspruch in der Dokumentation.
                ("documented", "documented", ..) => true,
                _ => false,
            }
        };
        let mut out: Vec<Conflict> = claims
            .into_iter()
            .filter_map(|((network, ip), c)| {
                let mut ids: Vec<Id> = c.iter().filter(|x| c.iter().any(|y| clash(x, y))).map(|x| x.0).collect();
                ids.sort_unstable();
                ids.dedup();
                (ids.len() > 1).then_some(Conflict { network, ip, entities: ids })
            })
            .collect();
        out.sort_by_key(|c| (c.network, ip::order(c.ip)));
        out
    }
}

/// Beobachtete Schnittstellen an die dokumentierten legen. Manuelle Angaben bleiben, Beobachtung ergänzt.
pub fn combine(manual: Vec<Interface>, sync: Vec<Interface>) -> Vec<Interface> {
    let mut out = manual;
    for s in sync {
        let ip = |i: &Interface| i.addresses.iter().any(|a| s.addresses.iter().any(|b| a.ip == b.ip && a.scope == b.scope));
        let at = out
            .iter()
            .position(|m| m.origin == "manual" && m.mac.is_some() && m.mac == s.mac)
            // Ohne dokumentierte MAC zählt die dokumentierte Adresse dieses Eintrags.
            .or_else(|| out.iter().position(|m| m.origin == "manual" && (m.mac.is_none() || s.mac.is_none()) && ip(m)))
            // Eine leere dokumentierte Schnittstelle gleichen Namens.
            .or_else(|| out.iter().position(|m| m.origin == "manual" && m.name.is_some() && m.name == s.name && (m.mac.is_none() || s.mac.is_none())));
        let Some(m) = at.map(|i| &mut out[i]) else {
            out.push(s);
            continue;
        };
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
                    a.state = if b.state == "observed" { b.state } else { std::mem::take(&mut a.state) };
                    a.first_seen = b.first_seen;
                    a.last_seen = b.last_seen;
                    if a.assignment == "unknown" {
                        a.assignment = b.assignment;
                    }
                }
                None => m.addresses.push(b),
            }
        }
    }
    for i in &mut out {
        let seen: Vec<(Option<Id>, bool)> = i.addresses.iter().filter(|a| a.state == "observed" && a.scope == "lan").map(|a| (a.network, a.ip.is_ipv4())).collect();
        for a in i.addresses.iter_mut().filter(|a| a.scope == "lan") {
            a.deviates = a.state == "documented" && a.network.is_some() && seen.contains(&(a.network, a.ip.is_ipv4()));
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
        Address { id: 0, ip: ip.parse().unwrap(), network: net, network_auto: true, scope: "lan".into(), assignment: "static".into(), state: "documented".into(), origin: "manual".into(), deviates: false, first_seen: None, last_seen: None }
    }
    pub fn iface(mac: Option<&str>, a: Vec<Address>) -> Interface {
        Interface { id: 0, name: None, mac: mac.map(Into::into), mac_class: None, medium: "lan".into(), uplink: None, uplink_detail: None, origin: "manual".into(), addresses: a }
    }
    pub fn ent(id: Id, name: &str, ifs: Vec<Interface>) -> Entity {
        Entity { id, name: name.into(), kind: "server".into(), status: "documented".into(), sources: vec!["manual".into()], interfaces: ifs, ..Default::default() }
    }
    pub fn net(id: Id, cidr: &str) -> Network {
        Network { id, domain: "default".into(), cidr: cidr.parse().unwrap(), vlan: Some(id), name: format!("Netz {id}"), description: None, gateway: None, origin: "manual".into(), ranges: vec![] }
    }
    pub fn inv(e: Vec<Entity>, n: Vec<Network>) -> Inventory {
        Inventory::new(e, n, vec![], vec![], vec![])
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

    #[test]
    fn observed_conflict_needs_time_and_macs() {
        let obs = |ip: &str, seen: i64| {
            let mut a = addr(ip, Some(1));
            a.state = "observed".into();
            a.last_seen = Some(seen);
            a
        };
        let mk = |t2| {
            inv(
                vec![
                    ent(1, "a", vec![iface(Some("00:00:5e:00:53:01"), vec![obs("10.77.1.5", 0)])]),
                    ent(2, "b", vec![iface(Some("00:00:5e:00:53:02"), vec![obs("10.77.1.5", t2)])]),
                ],
                vec![net(1, "10.77.1.0/24")],
            )
        };
        assert_eq!(mk(3_600_000).conflicts().len(), 1);
        assert_eq!(mk(2 * CONFLICT_WINDOW_MS).conflicts().len(), 0);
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
            i.origin = "sync".into();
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
