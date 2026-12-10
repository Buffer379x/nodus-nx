//! Prüffälle aus docs/SYNCHRONIZATION.md mit erfundenen Antworten.
use nodus_core::{ConflictKind, Entity, Inventory, ObsAddr, ObsInterface, ObsNetwork, Record, Snapshot};
use nodus_store::{ChangeQuery, Counts, EntityInput, IntegrationInput, NetworkInput, Store, Vault};
use serde_json::{json, Value};
use std::sync::Arc;

struct T {
    dir: tempfile::TempDir,
    s: Store,
    vault: Vault,
    net: i64,
}

impl T {
    async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let s = Store::open(dir.path()).await.unwrap();
        let vault = Vault::open(&dir.path().join("secret.key")).unwrap();
        let net = s.save_network(None, NetworkInput { cidr: "10.77.20.0/24".into(), name: "Server".into(), vlan: Some(20), description: None, gateway: None, domain: None }).await.unwrap();
        Self { dir, s, vault, net }
    }
    async fn integration(&self, kind: &str, name: &str, options: Value) -> i64 {
        self.s.save_integration(&self.vault, None, IntegrationInput { kind: kind.into(), name: name.into(), base_url: "https://10.77.20.10".into(), secret: "geheim-77".into(), enabled: true, interval_min: 5, on_start: true, options }).await.unwrap()
    }
    async fn doc(&self, v: Value) -> i64 {
        self.s.create_entity(serde_json::from_value::<EntityInput>(v).unwrap()).await.unwrap()
    }
    async fn inv(&self) -> Arc<Inventory> {
        self.s.inventory().await.unwrap()
    }
    async fn sync(&self, i: i64, records: Vec<Record>) -> Counts {
        self.s.apply(i, snap(records)).await.unwrap()
    }
    async fn get(&self, name: &str) -> Entity {
        let inv = self.inv().await;
        let l: Vec<&Entity> = inv.entities.iter().filter(|e| e.name == name).collect();
        assert_eq!(l.len(), 1, "{name}: {:?}", inv.entities.iter().map(|e| &e.name).collect::<Vec<_>>());
        l[0].clone()
    }
    async fn count(&self) -> usize {
        self.inv().await.entities.len()
    }
    async fn history(&self) -> Vec<String> {
        let l = self.s.changes(ChangeQuery { limit: Some(500), ..Default::default() }).await.unwrap();
        l.iter().map(|c| format!("{} {} {} {}>{} {}", c.subject, c.kind, c.field.as_deref().unwrap_or(""), c.old.as_deref().unwrap_or(""), c.new.as_deref().unwrap_or(""), c.source)).collect()
    }
    async fn cases(&self) -> Vec<(String, String)> {
        self.s.open_cases().await.unwrap().into_iter().map(|c| (c.record_name, c.entity_name)).collect()
    }
}

fn snap(records: Vec<Record>) -> Snapshot {
    Snapshot { records, complete: ["host", "container", "vm", "device", "client", "disk"].into(), ..Default::default() }
}

fn ifc(mac: Option<&str>, ip: Option<(&str, &str)>) -> ObsInterface {
    ObsInterface { mac: mac.map(Into::into), medium: "lan".into(), addresses: ip.map(|(a, s)| ObsAddr { ip: a.into(), scope: s.into(), assignment: "unknown".into(), observed: true }).into_iter().collect(), ..Default::default() }
}

fn rec(kind: &str, key: &str, name: &str, i: Vec<ObsInterface>) -> Record {
    let mut r = Record::new(kind, key);
    r.set("name", name).set("kind", match kind { "host" => "server", "container" => "container", "vm" => "vm", "device" => "switch", "disk" => "disk", _ => "" });
    r.interfaces = i;
    if matches!(kind, "container" | "vm" | "disk") {
        r.host = Some("host".into());
    }
    r
}

const HOST_MAC: &str = "00:00:5e:00:53:10";

fn host() -> Record {
    rec("host", "host", "Fels", vec![ifc(Some(HOST_MAC), Some(("10.77.20.10", "lan")))])
}
fn ct(name: &str, image: &str, mac: Option<&str>, ip: Option<(&str, &str)>) -> Record {
    let mut r = rec("container", name, name, if mac.is_some() || ip.is_some() { vec![ifc(mac, ip)] } else { vec![] });
    r.set("image", image);
    r
}
fn client(key: &str, name: &str, mac: &str, ip: &str) -> Record {
    rec("client", key, name, vec![ifc(Some(mac), Some((ip, "lan")))])
}

#[tokio::test]
async fn container_update_is_no_duplicate() {
    let t = T::new().await;
    let i = t.integration("unraid", "Fels", json!({})).await;
    t.sync(i, vec![host(), ct("medien", "bild:1", Some("02:42:0a:4d:14:1f"), Some(("10.77.20.31", "lan")))]).await;
    let a = t.get("medien").await;
    assert_eq!((a.image.as_deref(), a.status.as_str(), a.sources.clone()), (Some("bild:1"), "online", vec!["unraid".to_string()]));
    assert_eq!(a.host, Some(t.get("Fels").await.id));
    assert_eq!(a.addresses().next().unwrap().network, Some(t.net));
    // Neues Image, neue MAC, derselbe Name.
    let c = t.sync(i, vec![host(), ct("medien", "bild:2", Some("02:42:0a:4d:14:99"), Some(("10.77.20.31", "lan")))]).await;
    assert_eq!((c.changed, c.created), (1, 0));
    let b = t.get("medien").await;
    assert_eq!((b.id, b.image.as_deref(), b.interfaces.len()), (a.id, Some("bild:2"), 1));
    let h = t.history().await;
    assert!(h.contains(&"medien changed image bild:1>bild:2 unraid".to_string()) && h.contains(&"medien created  > unraid".to_string()), "{h:?}");
    // Unverändert: nichts schreiben, nichts melden.
    let rev = t.s.revision();
    let n = t.history().await.len();
    t.sync(i, vec![host(), ct("medien", "bild:2", Some("02:42:0a:4d:14:99"), Some(("10.77.20.31", "lan")))]).await;
    assert_eq!((t.s.revision(), t.history().await.len()), (rev, n));
}

#[tokio::test]
async fn documented_entries_are_found_and_kept() {
    let t = T::new().await;
    let h = t.doc(json!({"set": {"name": "Speicher", "kind": "server"}, "interfaces": [{"medium": "lan", "addresses": [{"ip": "10.77.20.10", "assignment": "static"}]}]})).await;
    let m = t.doc(json!({"set": {"name": "Medien Server", "kind": "container", "host": h.to_string(), "category": "Dienste", "image": "von-hand"}, "interfaces": [{"medium": "virtual", "addresses": [{"ip": "10.77.20.31"}]}]})).await;
    let i = t.integration("unraid", "Fels", json!({})).await;
    t.sync(i, vec![host(), ct("medien-server", "bild:1", Some("02:42:0a:4d:14:1f"), Some(("10.77.20.31", "lan")))]).await;
    assert_eq!(t.count().await, 2, "{:?}", t.history().await);
    let e = t.get("Medien Server").await;
    assert_eq!((e.id, e.image.as_deref(), e.interfaces.len(), e.interfaces[0].mac.as_deref()), (m, Some("von-hand"), 1, Some("02:42:0a:4d:14:1f")));
    assert!(e.overridden.contains(&"image".to_string()) && e.sources.contains(&"unraid".to_string()) && e.sources.contains(&"manual".to_string()));
    let a = &e.interfaces[0].addresses[0];
    assert_eq!((a.state.as_str(), a.origin.as_str(), e.interfaces[0].addresses.len()), ("observed", "manual", 1));
    assert_eq!(t.get("Speicher").await.id, h);
    // Der Wert der Quelle bleibt abrufbar.
    let f = t.s.fields(m).await.unwrap().into_iter().find(|f| f.field == "image").unwrap();
    assert_eq!((f.value.as_deref(), f.values["unraid"].as_str()), (Some("von-hand"), "bild:1"));
}

#[tokio::test]
async fn same_name_on_two_hosts_stays_apart() {
    let t = T::new().await;
    let (a, b) = (t.integration("unraid", "A", json!({})).await, t.integration("docker", "B", json!({})).await);
    t.sync(a, vec![host(), ct("medien", "bild:1", None, None)]).await;
    let mut other = rec("host", "host", "Berg", vec![ifc(Some("00:00:5e:00:53:11"), Some(("10.77.20.11", "lan")))]);
    other.set("hostname", "berg");
    t.sync(b, vec![other, ct("medien", "bild:1", None, None)]).await;
    let inv = t.inv().await;
    let l: Vec<_> = inv.entities.iter().filter(|e| e.name == "medien").collect();
    assert_eq!(l.len(), 2);
    assert_ne!(l[0].host, l[1].host);
}

#[tokio::test]
async fn host_network_and_ipvlan_are_no_conflict() {
    let t = T::new().await;
    let i = t.integration("unraid", "Fels", json!({})).await;
    let mut l = vec![host()];
    l.extend((0..5).map(|n| ct(&format!("dienst{n}"), "bild", None, Some(("10.77.20.10", "host_shared")))));
    // ipvlan: zehn Container ohne eigene MAC
    for n in 0..10 {
        let ip = format!("10.77.20.{}", 100 + n);
        l.push(ct(&format!("kapsel{n}"), "bild", None, Some((&ip, "lan"))));
    }
    t.sync(i, l).await;
    let u = t.integration("unifi", "Netz", json!({})).await;
    // UniFi sieht nur die MAC des Hosts, mit der Adresse eines Containers.
    t.sync(u, vec![client("c1", "fels", HOST_MAC, "10.77.20.103")]).await;
    let inv = t.inv().await;
    assert!(inv.conflicts().is_empty(), "{:?}", inv.conflicts());
    assert_eq!(inv.entities.len(), 16);
    let h = t.get("Fels").await;
    assert_eq!(h.addresses().map(|a| a.ip.to_string()).collect::<Vec<_>>(), ["10.77.20.10"], "die Adresse gehört dem Container");
    assert_eq!(h.sources.len(), 2);
}

#[tokio::test]
async fn macvlan_container_and_unifi_client_meet() {
    let m = "02:42:0a:4d:14:1f";
    // In beiden Reihenfolgen.
    for first in ["unraid", "unifi"] {
        let t = T::new().await;
        let (a, b) = (t.integration("unraid", "Fels", json!({})).await, t.integration("unifi", "Netz", json!({})).await);
        let ra = vec![host(), ct("medien", "bild", Some(m), Some(("10.77.20.31", "lan")))];
        let rb = vec![client("x1", "jellyhost", m, "10.77.20.31"), client("x2", "fels-nas", HOST_MAC, "10.77.20.10")];
        for k in [first, if first == "unraid" { "unifi" } else { "unraid" }] {
            if k == "unraid" { t.sync(a, ra.clone()).await } else { t.sync(b, rb.clone()).await };
        }
        // Spätestens der nächste Lauf räumt auf.
        t.sync(a, ra).await;
        t.sync(b, rb).await;
        assert_eq!(t.count().await, 2, "{first}: {:?}", t.history().await);
        let e = t.get("medien").await;
        assert_eq!((e.sources.len(), e.interfaces.len(), e.interfaces[0].addresses.len()), (2, 1, 1));
        assert_eq!(t.get("Fels").await.sources.len(), 2);
    }
}

#[tokio::test]
async fn stopped_container_keeps_fixed_address() {
    let t = T::new().await;
    let i = t.integration("unraid", "Fels", json!({})).await;
    let mut c = ct("fotos", "bild", None, None);
    c.state = "stopped".into();
    c.interfaces = vec![ObsInterface { medium: "virtual".into(), addresses: vec![ObsAddr { ip: "10.77.20.40".into(), scope: "lan".into(), assignment: "static".into(), observed: false }], ..Default::default() }];
    t.sync(i, vec![host(), c]).await;
    let e = t.get("fotos").await;
    assert_eq!((e.status_name(), e.interfaces[0].addresses[0].state.as_str()), ("gestoppt", "configured"));
    // Ein anderes Gerät nutzt die Adresse: ein Hinweis, kein roter Konflikt.
    let u = t.integration("unifi", "Netz", json!({})).await;
    t.sync(u, vec![client("1", "fremd", "00:00:5e:00:53:44", "10.77.20.40")]).await;
    let inv = t.inv().await;
    assert_eq!((inv.conflicts().len(), inv.conflicts()[0].kind, inv.in_conflict(e.id)), (1, ConflictKind::Potential, false));
}

#[tokio::test]
async fn dhcp_change_and_swap() {
    let t = T::new().await;
    let u = t.integration("unifi", "Netz", json!({})).await;
    let (a, b) = ("00:00:5e:00:53:21", "00:00:5e:00:53:22");
    t.sync(u, vec![client("1", "Eins", a, "10.77.20.51"), client("2", "Zwei", b, "10.77.20.52")]).await;
    let one = t.get("Eins").await.id;
    t.sync(u, vec![client("1", "Eins", a, "10.77.20.52"), client("2", "Zwei", b, "10.77.20.51")]).await;
    let e = t.get("Eins").await;
    assert_eq!((e.id, e.main_address().unwrap().ip.to_string().as_str(), e.addresses().count()), (one, "10.77.20.52", 1));
    assert!(t.inv().await.conflicts().is_empty());
    assert!(t.history().await.contains(&"Eins changed ip 10.77.20.51>10.77.20.52 unifi".to_string()));
    // Dokumentierte Adresse weicht ab und bleibt sichtbar.
    let d = t.doc(json!({"set": {"name": "Drei"}, "interfaces": [{"medium": "lan", "mac": "00:00:5e:00:53:23", "addresses": [{"ip": "10.77.20.60", "assignment": "static"}]}]})).await;
    t.sync(u, vec![client("1", "Eins", a, "10.77.20.52"), client("2", "Zwei", b, "10.77.20.51"), client("3", "irgendwie", "00:00:5e:00:53:23", "10.77.20.61")]).await;
    let e = t.get("Drei").await;
    assert_eq!((e.id, e.addresses().count(), e.interfaces[0].addresses[0].deviates), (d, 2, true));
}

#[tokio::test]
async fn lan_and_wifi_of_one_device() {
    let t = T::new().await;
    let d = t.doc(json!({"set": {"name": "Fernseher", "kind": "media"}, "interfaces": [{"medium": "lan", "mac": "00:00:5e:00:53:31", "addresses": [{"ip": "10.77.20.71"}]}, {"medium": "wifi", "mac": "00:00:5e:00:53:32", "addresses": [{"ip": "10.77.20.72"}]}]})).await;
    let u = t.integration("unifi", "Netz", json!({})).await;
    t.sync(u, vec![client("1", "tv", "00:00:5e:00:53:31", "10.77.20.71"), client("2", "tv-funk", "00:00:5e:00:53:32", "10.77.20.72")]).await;
    let e = t.get("Fernseher").await;
    assert_eq!((t.count().await, e.id, e.interfaces.len(), e.status.as_str()), (1, d, 2, "online"));
}

#[tokio::test]
async fn private_mac_changes_three_times() {
    let t = T::new().await;
    let u = t.integration("unifi", "Netz", json!({})).await;
    t.sync(u, vec![client("1", "Telefon", "02:00:5e:00:53:41", "10.77.20.81")]).await;
    for n in 2..=4 {
        t.sync(u, vec![client(&n.to_string(), "Telefon", &format!("02:00:5e:00:53:4{n}"), "10.77.20.81")]).await;
        t.sync(u, vec![client(&n.to_string(), "Telefon", &format!("02:00:5e:00:53:4{n}"), "10.77.20.81")]).await;
    }
    // Nie automatisch verschmolzen, sondern vorgeschlagen.
    assert_eq!(t.count().await, 4);
    let c = t.cases().await;
    assert!(!c.is_empty() && c.iter().all(|x| x.0 == "Telefon"), "{c:?}");
    assert!(t.inv().await.entities.iter().any(|e| e.status_name() == "unklar"));
}

#[tokio::test]
async fn duplicate_mac_in_documentation_asks() {
    let t = T::new().await;
    for n in ["Lampe", "Lampe alt"] {
        t.doc(json!({"set": {"name": n}, "interfaces": [{"medium": "lan", "mac": "00:00:5e:00:53:51", "addresses": []}]})).await;
    }
    let u = t.integration("unifi", "Netz", json!({})).await;
    t.sync(u, vec![client("1", "esp", "00:00:5e:00:53:51", "10.77.20.90")]).await;
    assert_eq!(t.cases().await.len(), 2);
    assert_eq!(t.get("esp").await.status_name(), "unklar");
    // Doppelte Zeile entfernt: der nächste Lauf ordnet zu, der Vorschlag verschwindet.
    let old = t.get("Lampe alt").await.id;
    t.s.delete_entity(old).await.unwrap();
    t.sync(u, vec![client("1", "esp", "00:00:5e:00:53:51", "10.77.20.90")]).await;
    assert_eq!((t.count().await, t.cases().await.len(), t.get("Lampe").await.sources.len()), (1, 0, 2));
}

#[tokio::test]
async fn disappearing() {
    let t = T::new().await;
    let i = t.integration("unraid", "Fels", json!({})).await;
    let full = || vec![host(), ct("medien", "bild", None, None), rec("vm", "u1", "fenster", vec![])];
    t.sync(i, full()).await;
    for _ in 0..2 {
        t.sync(i, vec![host()]).await;
        assert!(t.get("medien").await.archived_at.is_none());
    }
    // Unvollständig zählt nicht.
    t.s.apply(i, Snapshot { records: vec![host()], complete: ["host"].into(), ..Default::default() }).await.unwrap();
    assert!(t.get("medien").await.archived_at.is_none());
    t.sync(i, vec![host()]).await;
    assert!(t.get("medien").await.archived_at.is_some());
    assert_eq!(t.get("fenster").await.status_name(), "nicht beobachtet");
    t.sync(i, full()).await;
    let m = t.get("medien").await;
    assert!(m.archived_at.is_none() && m.status == "online");
    assert!(t.history().await.iter().any(|h| h.starts_with("medien restored")));
    // Abschaltbar.
    let t = T::new().await;
    let i = t.integration("unraid", "Fels", json!({"archive": false})).await;
    t.sync(i, full()).await;
    for _ in 0..4 {
        t.sync(i, vec![host()]).await;
    }
    assert!(t.get("medien").await.archived_at.is_none());
}

#[tokio::test]
async fn many_missing_waits() {
    let t = T::new().await;
    let u = t.integration("unifi", "Netz", json!({})).await;
    let all: Vec<Record> = (0..20).map(|n| client(&n.to_string(), &format!("g{n}"), &format!("00:00:5e:00:53:{:02x}", 0x60 + n), &format!("10.77.20.{}", 100 + n))).collect();
    t.sync(u, all.clone()).await;
    let online = async || t.inv().await.entities.iter().filter(|e| e.status == "online").count();
    for _ in 0..2 {
        let c = t.sync(u, all[..8].to_vec()).await;
        assert_eq!(c.waiting, ["client"]);
        assert_eq!(online().await, 20);
    }
    // Danach gilt die normale Geduld von zwei Läufen.
    t.sync(u, all[..8].to_vec()).await;
    assert_eq!(online().await, 20);
    t.sync(u, all[..8].to_vec()).await;
    assert_eq!(online().await, 8);
    t.sync(u, vec![]).await;
    t.sync(u, all).await;
    assert_eq!(online().await, 20);
}

#[tokio::test]
async fn networks_fill_gaps_only() {
    let t = T::new().await;
    let u = t.integration("unifi", "Netz", json!({})).await;
    let n = |cidr: &str, vlan: i64, gw: &str| ObsNetwork { name: "Aus UniFi".into(), cidr: cidr.parse().unwrap(), vlan: Some(vlan), gateway: Some(gw.parse().unwrap()), dhcp: None };
    let mut a = n("10.77.20.0/24", 99, "10.77.20.1");
    a.dhcp = Some(("10.77.20.100".parse().unwrap(), "10.77.20.199".parse().unwrap()));
    t.s.apply(u, Snapshot { networks: vec![a, n("10.77.30.0/24", 30, "10.77.30.1")], ..Default::default() }).await.unwrap();
    let inv = t.inv().await;
    let x = inv.network(t.net).unwrap();
    assert_eq!((x.name.as_str(), x.vlan, x.gateway.unwrap().to_string().as_str(), x.ranges.len()), ("Server", Some(20), "10.77.20.1", 1));
    let y = inv.networks.iter().find(|n| n.vlan == Some(30)).unwrap();
    assert_eq!((y.name.as_str(), y.origin.as_str()), ("Aus UniFi", "unifi"));
}

#[tokio::test]
async fn chosen_host_and_restart() {
    let t = T::new().await;
    let h = t.doc(json!({"set": {"name": "Ganz anders", "kind": "server"}})).await;
    let i = t.integration("unraid", "Fels", json!({"host": h})).await;
    t.sync(i, vec![host(), ct("medien", "bild", None, None)]).await;
    assert_eq!(t.get("medien").await.host, Some(h));
    let T { dir, s, .. } = t;
    s.close().await;
    let s = Store::open(dir.path()).await.unwrap();
    s.apply(i, snap(vec![host(), ct("medien", "bild", None, None)])).await.unwrap();
    assert_eq!(s.inventory().await.unwrap().entities.len(), 2);
}

#[tokio::test]
async fn removing_an_integration() {
    let t = T::new().await;
    let d = t.doc(json!({"set": {"name": "Lampe"}, "interfaces": [{"medium": "lan", "mac": "00:00:5e:00:53:71"}]})).await;
    let u = t.integration("unifi", "Netz", json!({})).await;
    let list = || vec![client("1", "lampe", "00:00:5e:00:53:71", "10.77.20.61"), client("2", "Neu", "00:00:5e:00:53:72", "10.77.20.62")];
    t.sync(u, list()).await;
    t.s.delete_integration(u, true).await.unwrap();
    let n = t.get("Neu").await;
    assert_eq!((t.count().await, n.sources.clone(), n.interfaces[0].mac.as_deref(), n.main_address().unwrap().ip.to_string().as_str(), n.status.as_str()), (2, vec!["manual".to_string()], Some("00:00:5e:00:53:72"), "10.77.20.62", "documented"));
    let t2 = T::new().await;
    let u = t2.integration("unifi", "Netz", json!({})).await;
    t2.sync(u, list()).await;
    t2.s.delete_integration(u, false).await.unwrap();
    assert_eq!(t2.count().await, 0);
    let _ = d;
}

#[tokio::test]
async fn secrets_and_backups() {
    let t = T::new().await;
    let u = t.integration("unraid", "Fels", json!({})).await;
    assert_eq!(t.s.with_secret(&t.vault, u).await.unwrap().1.unwrap().as_str(), "geheim-77");
    // Neues Ziel ohne neuen Zugang wird abgelehnt.
    let x = |secret: &str| IntegrationInput { kind: "unraid".into(), name: "Fels".into(), base_url: "https://10.77.20.99".into(), secret: secret.into(), enabled: true, interval_min: 5, on_start: true, options: json!({}) };
    assert!(t.s.save_integration(&t.vault, Some(u), x("")).await.is_err());
    assert!(t.s.save_integration(&t.vault, Some(u), x("neu-88")).await.is_ok());
    assert!(t.s.due().await.unwrap().is_empty(), "ohne Prüfung kein Abgleich");
    t.s.save_report(&t.s.integration(u).await.unwrap(), &json!({"ok": true}), true).await.unwrap();
    assert_eq!(t.s.due().await.unwrap(), [u]);
    t.s.set_setting("appearance", &json!({})).await.unwrap();
    t.s.exec("INSERT INTO user (id, name, password, created_at) VALUES (1, 'ich', 'x', 0)").await.unwrap();

    let path = |n: &str| t.dir.path().join("backups").join(n);
    let plain = t.s.backup("manual").await.unwrap();
    let sealed = t.s.backup_sealed(&t.vault, "ein langes passwort").await.unwrap();
    assert!(t.s.backup_sealed(&t.vault, "kurz").await.is_err());
    for f in [&plain, &sealed] {
        let b = std::fs::read(path(f)).unwrap();
        assert!(!b.windows(6).any(|w| w == b"neu-88"));
    }
    // Neuer Host mit anderem Schlüssel.
    let t2 = T::new().await;
    let bad = t2.s.restore(&path(&sealed), Some((&t2.vault, "falsches passwort")), false).await;
    assert!(bad.unwrap_err().to_string().contains("passt nicht"));
    t2.s.restore(&path(&sealed), Some((&t2.vault, "ein langes passwort")), false).await.unwrap();
    assert_eq!(t2.s.with_secret(&t2.vault, u).await.unwrap().1.unwrap().as_str(), "neu-88");
    assert!(t2.s.locked(&t2.vault).await.unwrap().is_empty() && t2.s.due().await.unwrap().is_empty());
    assert_eq!(t2.s.locked(&t.vault).await.unwrap(), ["Fels"]);
    t2.s.restore(&path(&plain), None, false).await.unwrap();
    assert!(t2.s.with_secret(&t2.vault, u).await.unwrap().1.is_none());
    // Ein Zugang gehört zu seinem Ziel: wer die Adresse oder den Fingerabdruck in der Datei ändert, bekommt ihn nicht.
    for sql in ["UPDATE integration SET base_url = 'https://10.77.20.66'", "UPDATE integration SET tls_pin = 'AA'", "UPDATE integration SET kind = 'duplicati'"] {
        let o = tempfile::tempdir().unwrap();
        std::fs::copy(path(&sealed), o.path().join("nodus.db")).unwrap();
        let e = Store::open(o.path()).await.unwrap();
        e.exec(sql).await.unwrap();
        let made = o.path().join("made");
        e.exec(&format!("VACUUM INTO '{}'", made.display())).await.unwrap();
        t2.s.restore(&made, Some((&t2.vault, "ein langes passwort")), false).await.unwrap();
        assert!(t2.s.with_secret(&t2.vault, u).await.unwrap().1.is_none(), "{sql}");
    }
    // Der Fingerabdruck wechselt mit Wissen der Person, der Zugang bleibt nutzbar. Eine Prüfung des alten Ziels zählt dann nicht mehr.
    let before = t.s.integration(u).await.unwrap();
    let pin = vec!["AB"; 32].join(":");
    t.s.set_pin(&t.vault, u, Some(&pin)).await.unwrap();
    assert_eq!(t.s.with_secret(&t.vault, u).await.unwrap().1.unwrap().as_str(), "neu-88");
    t.s.save_report(&before, &json!({}), true).await.unwrap();
    assert!(!t.s.integration(u).await.unwrap().passed);
    // Zugang in der Bindung bis Version 0.6.
    let old = t.vault.seal(&format!("integration:{u}"), "alt-99").unwrap();
    t.s.exec(&format!("UPDATE integration SET secret = x'{}'", old.iter().map(|b| format!("{b:02x}")).collect::<String>())).await.unwrap();
    t.s.renew_secrets(&t.vault).await.unwrap();
    assert_eq!(t.s.with_secret(&t.vault, u).await.unwrap().1.unwrap().as_str(), "alt-99");
    // Export ohne Zugang.
    assert!(!t.s.dump(true).await.unwrap().to_string().contains("secret"));
}

#[tokio::test]
async fn merge_manual_value_split() {
    let t = T::new().await;
    let u = t.integration("unifi", "Netz", json!({})).await;
    let l = || vec![client("1", "tv", "00:00:5e:00:53:31", "10.77.20.71"), client("2", "tv-funk", "00:00:5e:00:53:32", "10.77.20.72")];
    t.sync(u, l()).await;
    let (a, b) = (t.get("tv").await.id, t.get("tv-funk").await.id);
    let set = async |id: i64, v: Value| t.s.update_entity(id, serde_json::from_value(v).unwrap()).await.unwrap();
    set(a, json!({"set": {"name": "Fernseher", "location": "Wohnzimmer"}, "tags": ["groß"]})).await;
    set(b, json!({"set": {"location": "Keller", "vendor": "Beispielwerk"}, "tags": ["funk"]})).await;
    let c = t.s.merge_preview(a, b).await.unwrap();
    assert_eq!((c.len(), c[0].field.as_str(), c[0].from.as_deref(), c[0].into.as_deref()), (1, "location", Some("Keller"), Some("Wohnzimmer")));
    let op = t.s.merge(a, b, &[]).await.unwrap();
    let e = t.get("Fernseher").await;
    assert_eq!((t.count().await, e.interfaces.len(), e.location.as_deref(), e.vendor.as_deref(), e.tags.len()), (1, 2, Some("Wohnzimmer"), Some("Beispielwerk"), 2));
    assert!(t.s.merge(a, b, &[]).await.is_err() && t.s.merge(a, a, &[]).await.is_err());
    // Der Abgleich ändert daran nichts.
    t.sync(u, l()).await;
    assert_eq!(t.count().await, 1);
    // Danach von Hand geändert: bleibt beim Rückgängigmachen.
    set(a, json!({"set": {"vendor": "Anderswerk"}})).await;
    t.s.undo(op).await.unwrap();
    let (x, y) = (t.get("Fernseher").await, t.get("tv-funk").await);
    assert_eq!((x.interfaces.len(), x.vendor.as_deref(), x.tags.len()), (1, Some("Anderswerk"), 1));
    assert_eq!((y.id, y.interfaces.len(), y.location.as_deref(), y.vendor.as_deref(), y.tags.len()), (b, 1, Some("Keller"), Some("Beispielwerk"), 1));
    t.sync(u, l()).await;
    assert_eq!(t.count().await, 2);
    // Wahl beim Zusammenführen, dann Datensatz lösen.
    t.s.merge(a, b, &["location".into()]).await.unwrap();
    assert_eq!(t.get("Fernseher").await.location.as_deref(), Some("Keller"));
    let links = t.s.links(a).await.unwrap();
    let r = links.iter().find(|x| x.name == "tv-funk").unwrap();
    let (new, op) = t.s.split(r.id).await.unwrap();
    assert_eq!((t.get("Fernseher").await.interfaces.len(), t.get("tv-funk").await.id), (1, new));
    for _ in 0..2 {
        t.sync(u, l()).await;
    }
    assert_eq!((t.count().await, t.cases().await.len()), (2, 0));
    t.s.undo(op).await.unwrap();
    assert_eq!((t.count().await, t.get("Fernseher").await.interfaces.len()), (1, 2));
}

#[tokio::test]
async fn merge_moves_children_and_uplinks() {
    let t = T::new().await;
    let h1 = t.doc(json!({"set": {"name": "Alt", "kind": "server"}})).await;
    let h2 = t.doc(json!({"set": {"name": "Neu", "kind": "server", "host": h1.to_string()}})).await;
    let c = t.doc(json!({"set": {"name": "kind", "kind": "container", "host": h1.to_string()}, "interfaces": [{"medium": "lan", "uplink": h1}]})).await;
    let op = t.s.merge(h2, h1, &[]).await.unwrap();
    let inv = t.inv().await;
    let k = inv.entity(c).unwrap();
    assert_eq!((k.host, k.interfaces[0].uplink, inv.entity(h2).unwrap().host), (Some(h2), Some(h2), None));
    t.s.undo(op).await.unwrap();
    let k = t.get("kind").await;
    assert_eq!((k.host, k.interfaces[0].uplink), (Some(h1), Some(h1)));
}

#[tokio::test]
async fn deciding_cases() {
    let t = T::new().await;
    let d = t.doc(json!({"set": {"name": "Telefon"}, "interfaces": [{"medium": "wifi", "mac": "02:00:5e:00:53:01", "addresses": [{"ip": "10.77.20.5"}]}]})).await;
    let u = t.integration("unifi", "Netz", json!({})).await;
    let l = || vec![client("1", "Telefon", "02:00:5e:00:53:02", "10.77.20.6")];
    t.sync(u, l()).await;
    let case = t.s.open_cases().await.unwrap().remove(0);
    assert_eq!((case.entity, case.macs.len(), case.ips.len()), (d, 1, 1));
    // Getrennt lassen wird gemerkt und lässt sich zurücknehmen.
    let op = t.s.decide(case.id, false).await.unwrap();
    t.sync(u, l()).await;
    assert!(t.s.open_cases().await.unwrap().is_empty());
    assert!(t.inv().await.entities.iter().all(|e| e.status_name() != "unklar"));
    t.s.undo(op).await.unwrap();
    let case = t.s.open_cases().await.unwrap().remove(0);
    let op = t.s.decide(case.id, true).await.unwrap();
    let e = t.get("Telefon").await;
    assert_eq!((e.id, e.interfaces.len(), e.status.as_str()), (d, 2, "online"));
    t.sync(u, l()).await;
    assert_eq!(t.count().await, 1);
    t.s.undo(op).await.unwrap();
    assert_eq!(t.count().await, 2);
    assert!(t.s.decide(99, true).await.is_err());
}

#[tokio::test]
async fn backup_jobs_stay_separate_from_manual_notes() {
    use nodus_core::Job;
    let t = T::new().await;
    let i = t.integration("duplicati", "Duplicati", json!({})).await;
    let job = |key: &str, name: &str, at: i64| Job { key: key.into(), name: name.into(), enabled: true, started: Some(at), duration: Some(60), keep: Some("3 Versionen".into()), ..Default::default() };
    let sync = |l: Vec<Job>| t.s.apply(i, Snapshot { jobs: Some(l), ..Default::default() });
    let c = sync(vec![job("1", "Fotos", 1_000), job("2", "Musik", 1_000)]).await.unwrap();
    assert_eq!((c.records, c.jobs), (2, 2));
    assert_eq!(sync(vec![job("1", "Fotos", 1_000), job("2", "Musik", 1_000)]).await.unwrap().jobs, 0, "unverändert");
    let atlas = t.doc(json!({"set": {"name": "atlas", "kind": "server"}, "interfaces": []})).await;
    let id = t.s.jobs().await.unwrap()[0].id;
    let edit = |m: Value, e: Vec<i64>| serde_json::from_value(json!({"manual": m, "entities": e})).unwrap();
    t.s.save_job(Some(id), edit(json!({"name": "Anders", "copy": "Schrank", "keep": ""}), vec![atlas])).await.unwrap();
    // Ein weiterer Lauf mit Fehler, der zweite Job fehlt.
    let mut f = job("1", "Fotos", 5_000);
    (f.error_at, f.error) = (Some(9_000), Some("voll".into()));
    sync(vec![f]).await.unwrap();
    let l = t.s.jobs().await.unwrap();
    assert_eq!((l[0].name(), l[0].failed(), l[0].runs.iter().map(|r| (r.at, r.ok)).collect::<Vec<_>>()), ("Fotos", true, vec![(9_000, false), (5_000, true), (1_000, true)]));
    assert_eq!((l[0].manual.get("copy").and_then(|v| v.as_str()), l[0].manual.len(), l[0].entities.as_slice(), l[1].present), (Some("Schrank"), 1, &[atlas][..], false));
    assert!(t.s.delete_job(id).await.is_err(), "kommt aus Duplicati");
    t.s.delete_job(l[1].id).await.unwrap();
    // Ohne Anbindung bleibt der Job als eigener.
    t.s.delete_integration(i, true).await.unwrap();
    let l = t.s.jobs().await.unwrap();
    assert_eq!((l.len(), l[0].integration.clone(), l[0].name(), l[0].manual["keep"].as_str(), l[0].manual["copy"].as_str(), l[0].runs.len()), (1, None, "Fotos", Some("3 Versionen"), Some("Schrank"), 3));
    for bad in [json!({}), json!({"name": "x", "time": "24:00"}), json!({"name": "x", "restored": "gestern"}), json!({"name": "x", "passwort": "y"}), json!({"name": "x", "time": 5})] {
        assert!(t.s.save_job(None, edit(bad.clone(), vec![])).await.is_err(), "{bad}");
    }
    assert!(t.s.save_job(None, edit(json!({"name": "x"}), vec![4711])).await.is_err());
    t.s.delete_entity(atlas).await.unwrap();
    assert!(t.s.jobs().await.unwrap()[0].entities.is_empty());
}

#[tokio::test]
async fn duplicati_sleeps_while_the_module_is_off() {
    let t = T::new().await;
    let i = t.integration("duplicati", "Duplicati", json!({})).await;
    t.s.save_report(&t.s.integration(i).await.unwrap(), &json!({}), true).await.unwrap();
    assert!(t.s.due().await.unwrap().is_empty());
    t.s.set_module("backup", true).await.unwrap();
    assert_eq!(t.s.due().await.unwrap(), [i]);
}

// --- 1.0.1: vergangene Beobachtungen, Zeitstempel, zufällige Container-MACs ---

const HOUR: i64 = 3600 * 1000;

/// Lokal verwaltete MAC wie bei Docker ab Version 28, je Generation eine andere.
fn random_mac(generation: u8, n: usize) -> String {
    format!("{:02x}:00:5e:00:53:{n:02x}", [0x4e, 0x52, 0xf2][generation as usize])
}
fn app(n: usize, generation: u8) -> Record {
    ct(&format!("app{n:02}"), "bild", Some(&random_mac(generation, n)), Some((&format!("10.77.20.{}", 100 + n), "lan")))
}
fn seen(n: usize, generation: u8) -> Record {
    client(&random_mac(generation, n), "", &random_mac(generation, n), &format!("10.77.20.{}", 100 + n))
}

impl T {
    /// Rückt alle Zeitstempel in die Vergangenheit, als wäre so viel Zeit vergangen.
    async fn age(&self, ms: i64) {
        for t in ["source_record SET first_seen = first_seen - {ms}, last_seen = last_seen - {ms}, gone_at = gone_at - {ms}", "address SET first_seen = first_seen - {ms}, last_seen = last_seen - {ms}", "entity SET last_seen = last_seen - {ms}"] {
            self.s.exec(&format!("UPDATE {}", t.replace("{ms}", &ms.to_string()))).await.unwrap();
        }
    }
    /// Container mit aktuellen MACs und aktuellen Adressen.
    async fn current(&self) -> (usize, Vec<String>, Vec<String>) {
        let inv = self.inv().await;
        let l: Vec<&Entity> = inv.entities.iter().filter(|e| e.kind == "container").collect();
        let mut macs: Vec<String> = l.iter().flat_map(|e| e.interfaces.iter().filter(|i| i.reported).filter_map(|i| i.mac.clone())).collect();
        let mut ips: Vec<String> = l.iter().flat_map(|e| e.addresses().filter(|a| a.state == "observed").map(|a| a.ip.to_string())).collect();
        macs.sort();
        macs.dedup();
        ips.sort();
        ips.dedup();
        (l.len(), macs, ips)
    }
}

#[tokio::test]
async fn macvlan_containers_recreated_with_new_macs() {
    for unraid_first in [true, false] {
        let t = T::new().await;
        let (a, b) = (t.integration("unraid", "Fels", json!({})).await, t.integration("unifi", "Netz", json!({})).await);
        let macs_of = |changed: u8| -> Vec<u8> { (0..44).map(|n| if n < 10 { changed } else { 0 }).collect() };
        let unraid = |g: &[u8]| [host()].into_iter().chain((0..44).map(|n| app(n, g[n]))).collect::<Vec<_>>();
        let unifi = |g: &[u8], old_too: bool| {
            let mut l = vec![client(HOST_MAC, "fels", HOST_MAC, "10.77.20.10")];
            l.extend((0..44).map(|n| seen(n, g[n])));
            if old_too {
                l.extend((0..10).map(|n| seen(n, 0)));
            }
            l
        };
        // 1. bis 4.: 44 Container, beide Quellen, zusammengeführt.
        t.sync(a, unraid(&macs_of(0))).await;
        t.sync(b, unifi(&macs_of(0), false)).await;
        let (n, macs, ips) = t.current().await;
        assert_eq!((t.count().await, n, macs.len(), ips.len()), (45, 44, 44, 44));
        assert!(t.inv().await.conflicts().is_empty(), "{:?}", t.inv().await.conflicts());
        // Manuelle Angaben an einem Container.
        let x = t.get("app03").await.id;
        t.s.update_entity(x, serde_json::from_value(json!({"set": {"description": "von Hand", "location": "Keller"}, "tags": ["wichtig"]})).unwrap()).await.unwrap();
        t.age(HOUR).await;
        // 5. bis 7.: zehn Container neu erstellt, gleiche Adresse, neue MAC. UniFi meldet eine Weile alte und neue Clients.
        let next = macs_of(1);
        if unraid_first {
            t.sync(a, unraid(&next)).await;
            t.sync(b, unifi(&next, true)).await;
        } else {
            t.sync(b, unifi(&next, true)).await;
            t.sync(a, unraid(&next)).await;
        }
        // 8. und 9.: Die alten Clients fehlen in vollständigen Antworten, weitere Läufe in beiden Reihenfolgen.
        t.age(HOUR).await;
        for _ in 0..3 {
            t.sync(b, unifi(&next, false)).await;
            t.sync(a, unraid(&next)).await;
        }
        // 10.: Ergebnis.
        let label = if unraid_first { "Unraid zuerst" } else { "UniFi zuerst" };
        let (n, macs, ips) = t.current().await;
        assert_eq!((t.count().await, n, macs.len(), ips.len()), (45, 44, 44, 44), "{label}: {:?}", t.history().await);
        let inv = t.inv().await;
        assert!(inv.conflicts().is_empty(), "{label}: {:?}", inv.conflicts());
        let e = t.get("app03").await;
        assert_eq!((e.id, e.description.as_deref(), e.location.as_deref(), e.tags.len()), (x, Some("von Hand"), Some("Keller"), 1), "{label}");
        // Die alte MAC bleibt als zuletzt gesehen nachvollziehbar, mit ihrem alten Zeitstempel.
        let old = e.interfaces.iter().find(|i| i.mac.as_deref() == Some(random_mac(0, 3).as_str())).expect("alte MAC");
        let a0 = &old.addresses[0];
        assert!(!old.reported && a0.state == "historical" && a0.last_seen.unwrap() < nodus_store::now() - HOUR / 2, "{label}: {old:?}");
        assert!(e.main_address().is_some_and(|m| m.state == "observed"));
        assert!(t.cases().await.is_empty(), "{label}: {:?}", t.cases().await);
    }
}

#[tokio::test]
async fn timestamps_only_for_what_a_source_saw() {
    let t = T::new().await;
    let (a, b) = (t.integration("unraid", "Fels", json!({})).await, t.integration("unifi", "Netz", json!({})).await);
    t.sync(a, vec![host(), app(1, 0)]).await;
    t.sync(b, vec![seen(1, 0), client("x", "Funk", "00:00:5e:00:53:61", "10.77.20.61")]).await;
    // Der alte Client verschwindet, der Container bekommt eine neue MAC.
    t.sync(a, vec![host(), app(1, 1)]).await;
    for _ in 0..2 {
        t.sync(b, vec![seen(1, 1), client("x", "Funk", "00:00:5e:00:53:61", "10.77.20.61")]).await;
    }
    t.age(2 * HOUR).await;
    let when = async |name: &str, mac: &str| t.get(name).await.interfaces.iter().find(|i| i.mac.as_deref() == Some(mac)).map(|i| i.addresses[0].last_seen.unwrap()).unwrap();
    let before = nodus_store::now() - HOUR;
    // Unvollständiger Lauf: nur was er enthält, wird aufgefrischt.
    let rev = t.s.revision();
    t.s.apply(b, Snapshot { records: vec![], complete: Default::default(), ..Default::default() }).await.unwrap();
    assert!(when("Funk", "00:00:5e:00:53:61").await < before);
    assert_eq!(t.s.revision(), rev);
    let mut other = app(2, 0);
    other.set("name", "app02");
    t.s.apply(a, Snapshot { records: vec![host(), app(1, 1), other], complete: ["host"].into(), ..Default::default() }).await.unwrap();
    t.age(2 * HOUR).await;
    t.s.apply(a, Snapshot { records: vec![host(), app(1, 1)], complete: ["host"].into(), ..Default::default() }).await.unwrap();
    assert!(when("app01", &random_mac(1, 1)).await > before);
    assert!(when("app02", &random_mac(0, 2)).await < before, "fehlt im unvollständigen Lauf");
    t.age(2 * HOUR).await;
    // Unraid sieht seinen Container: dessen Adresse wird frisch, die alte UniFi-Beobachtung desselben Eintrags nicht.
    t.sync(a, vec![host(), app(1, 1)]).await;
    assert_ne!(t.s.revision(), rev, "neue Zeitstempel verwerfen die Momentaufnahme");
    assert!(when("app01", &random_mac(1, 1)).await > before);
    assert!(when("app01", &random_mac(0, 1)).await < before);
    assert!(when("Funk", "00:00:5e:00:53:61").await < before);
    // UniFi frischt nur seine eigenen Clients auf.
    t.sync(b, vec![seen(1, 1), client("x", "Funk", "00:00:5e:00:53:61", "10.77.20.61")]).await;
    assert!(when("Funk", "00:00:5e:00:53:61").await > before);
    assert!(when("app01", &random_mac(0, 1)).await < before);
}

#[tokio::test]
async fn real_conflicts_stay_and_reuse_does_not() {
    let t = T::new().await;
    let u = t.integration("unifi", "Netz", json!({})).await;
    let (a, b) = ("00:00:5e:00:53:71", "00:00:5e:00:53:72");
    // Zwei Geräte melden sich gleichzeitig mit derselben Adresse.
    t.sync(u, vec![client("1", "Eins", a, "10.77.20.50"), client("2", "Zwei", b, "10.77.20.50")]).await;
    let inv = t.inv().await;
    assert_eq!((inv.conflicts().len(), inv.conflicts()[0].kind), (1, ConflictKind::Current));
    // Ein Container mit fester Adresse und ein fremdes Gerät: ebenfalls.
    let r = t.integration("unraid", "Fels", json!({})).await;
    t.sync(r, vec![host(), app(5, 0)]).await;
    t.sync(u, vec![client("1", "Eins", a, "10.77.20.50"), client("2", "Zwei", b, "10.77.20.50"), client("3", "Drei", "00:00:5e:00:53:73", "10.77.20.105")]).await;
    let inv = t.inv().await;
    assert_eq!(inv.conflicts().iter().filter(|c| c.kind == ConflictKind::Current).count(), 2, "{:?}", inv.conflicts());

    // Nacheinander dieselbe dynamische Adresse: kein Konflikt, das erste Gerät ist nur zuletzt gesehen.
    let t = T::new().await;
    let u = t.integration("unifi", "Netz", json!({})).await;
    t.sync(u, vec![client("1", "Eins", a, "10.77.20.50")]).await;
    for _ in 0..2 {
        t.sync(u, vec![]).await;
    }
    t.sync(u, vec![client("2", "Zwei", b, "10.77.20.50")]).await;
    assert!(t.inv().await.conflicts().is_empty());
    assert_eq!(t.get("Eins").await.addresses().next().unwrap().state, "historical");
    // Übergabe im selben Lauf: Das erste fehlt erstmals, ist also nicht mehr bestätigt.
    let t2 = T::new().await;
    let u2 = t2.integration("unifi", "Netz", json!({})).await;
    t2.sync(u2, vec![client("1", "Eins", a, "10.77.20.50")]).await;
    t2.sync(u2, vec![client("2", "Zwei", b, "10.77.20.50")]).await;
    assert!(t2.inv().await.conflicts().is_empty(), "{:?}", t2.inv().await.conflicts());
    // Kommt das erste zurück, während das zweite die Adresse hat, ist es wieder ein Konflikt.
    t.sync(u, vec![client("1", "Eins", a, "10.77.20.50"), client("2", "Zwei", b, "10.77.20.50")]).await;
    assert_eq!(t.inv().await.conflicts()[0].kind, ConflictKind::Current);
}

#[tokio::test]
async fn host_mac_stays_with_the_host() {
    // Ein einzelner ipvlan-Container, für den die Quelle die MAC des Hosts meldet.
    let t = T::new().await;
    let (a, b) = (t.integration("unraid", "Fels", json!({})).await, t.integration("unifi", "Netz", json!({})).await);
    t.sync(b, vec![client(HOST_MAC, "fels", HOST_MAC, "10.77.20.10")]).await;
    for _ in 0..2 {
        t.sync(a, vec![host(), ct("kapsel", "bild", Some(HOST_MAC), Some(("10.77.20.120", "lan")))]).await;
    }
    assert_eq!(t.get("Fels").await.sources.len(), 2);
}

#[tokio::test]
async fn container_in_two_networks() {
    let t = T::new().await;
    t.s.save_network(None, NetworkInput { cidr: "10.77.30.0/24".into(), name: "Dienste".into(), vlan: Some(30), description: None, gateway: None, domain: None }).await.unwrap();
    let (a, b) = (t.integration("unraid", "Fels", json!({})).await, t.integration("unifi", "Netz", json!({})).await);
    let (m1, m2) = (random_mac(0, 0x21), random_mac(1, 0x21));
    let mut c = ct("tor", "bild", Some(&m1), Some(("10.77.20.21", "lan")));
    c.interfaces.push(ifc(Some(&m2), Some(("10.77.30.21", "lan"))));
    for _ in 0..2 {
        t.sync(b, vec![client(&m1, "", &m1, "10.77.20.21"), client(&m2, "", &m2, "10.77.30.21")]).await;
        t.sync(a, vec![host(), c.clone()]).await;
    }
    let e = t.get("tor").await;
    assert_eq!((t.count().await, e.interfaces.len(), e.sources.len()), (2, 2, 2));
    assert!(t.inv().await.conflicts().is_empty());
}

#[tokio::test]
async fn existing_data_is_reconciled_on_start() {
    let t = T::new().await;
    let (a, b) = (t.integration("unraid", "Fels", json!({})).await, t.integration("unifi", "Netz", json!({})).await);
    t.sync(a, (0..3).map(|n| app(n, 0)).chain([host()]).collect()).await;
    t.sync(b, (0..3).map(|n| seen(n, 0)).collect()).await;
    t.sync(a, (0..3).map(|n| app(n, 1)).chain([host()]).collect()).await;
    t.sync(b, (0..3).map(|n| seen(n, 1)).chain((0..3).map(|n| seen(n, 0))).collect()).await;
    for _ in 0..2 {
        t.sync(b, (0..3).map(|n| seen(n, 1)).collect()).await;
    }
    let x = t.get("app01").await.id;
    t.s.update_entity(x, serde_json::from_value(json!({"set": {"description": "von Hand"}})).unwrap()).await.unwrap();
    // So sah eine Datenbank aus 1.0.0 aus: alles Beobachtete aktuell, ohne Herkunft, ein Client beim falschen Container.
    let wrong = t.get("app02").await.id;
    t.s.exec(&format!(
        "UPDATE address SET state = 'observed', record_id = NULL WHERE interface_id IN (SELECT id FROM interface WHERE origin = 'sync'); UPDATE interface SET present = 1; DELETE FROM setting WHERE key = 'derived'; \
         UPDATE source_record SET entity_id = {wrong}, link_level = 'certain' WHERE record_type = 'client' AND external_key = '{}'",
        random_mac(1, 0)
    ))
    .await
    .unwrap();
    t.s.close().await;
    let s = Store::open(t.dir.path()).await.unwrap();
    let inv = s.inventory().await.unwrap();
    assert!(inv.conflicts().is_empty(), "{:?}", inv.conflicts());
    let get = |n: &str| inv.entities.iter().find(|e| e.name == n).unwrap().clone();
    assert_eq!(get("app00").sources.len(), 2, "der Client gehört wieder zu seinem Container");
    assert_eq!(get("app01").description.as_deref(), Some("von Hand"));
    let past = |e: &Entity| e.addresses().filter(|a| a.state == "historical").count();
    assert_eq!((past(&get("app00")), past(&get("app01")), inv.entities.len()), (1, 1, 4));
    // Wiederholbar: ein zweiter, erzwungener Neuaufbau ändert nichts.
    let shape = async |s: &Store| {
        let inv = s.inventory().await.unwrap();
        let mut v: Vec<String> = inv.entities.iter().flat_map(|e| e.interfaces.iter().flat_map(move |i| i.addresses.iter().map(move |a| format!("{} {:?} {} {} {:?}", e.name, i.mac, a.ip, a.state, a.last_seen)))).collect();
        v.sort();
        (v, s.changes(ChangeQuery { limit: Some(500), ..Default::default() }).await.unwrap().len())
    };
    let first = shape(&s).await;
    s.exec("DELETE FROM setting WHERE key = 'derived'").await.unwrap();
    s.close().await;
    let s = Store::open(t.dir.path()).await.unwrap();
    assert_eq!(shape(&s).await, first);
}

#[tokio::test]
async fn vanished_random_clients_are_tidied() {
    let t = T::new().await;
    let (a, b) = (t.integration("unraid", "Fels", json!({})).await, t.integration("unifi", "Netz", json!({})).await);
    let (ghost, fixed, phone) = (client("06:00:5e:00:53:50", "", "06:00:5e:00:53:50", "10.77.20.150"), client("00:00:5e:00:53:51", "drucker", "00:00:5e:00:53:51", "10.77.20.151"), client("0a:00:5e:00:53:52", "handy", "0a:00:5e:00:53:52", "10.77.20.152"));
    let base = || client(HOST_MAC, "fels", HOST_MAC, "10.77.20.10");
    t.sync(a, vec![host(), app(0, 0)]).await;
    t.sync(b, vec![base(), seen(0, 0), ghost, fixed, phone.clone()]).await;
    let h = t.get("handy").await.id;
    t.s.update_entity(h, serde_json::from_value(json!({"set": {"description": "von Hand"}})).unwrap()).await.unwrap();
    // Container neu erstellt, die übrigen Clients sind weg.
    t.sync(a, vec![host(), app(0, 1)]).await;
    for _ in 0..3 {
        t.sync(b, vec![base(), seen(0, 1)]).await;
    }
    assert_eq!(t.get("app00").await.interfaces.len(), 2);
    let before = t.count().await;
    // Noch keinen Tag weg: Es bleibt alles.
    assert_eq!(t.s.tidy().await.unwrap(), (0, 0));
    t.age(nodus_store::TIDY_MS + HOUR).await;
    assert_eq!(t.s.tidy().await.unwrap(), (2, 1));
    let e = t.get("app00").await;
    assert_eq!(e.interfaces.iter().map(|i| i.mac.clone().unwrap()).collect::<Vec<_>>(), [random_mac(1, 0)]);
    assert_eq!(t.count().await, before - 1);
    assert!(t.history().await.iter().any(|l| l.contains(" deleted ") && l.ends_with("unifi")), "{:?}", t.history().await);
    // Feste MAC und Eintrag mit eigenen Angaben bleiben, das Handy findet sich wieder.
    assert_eq!(t.get("drucker").await.interfaces[0].addresses[0].state, "historical");
    t.sync(b, vec![base(), seen(0, 1), phone]).await;
    let p = t.get("handy").await;
    assert_eq!((p.id, p.description.as_deref(), p.main_address().map(|a| a.state.as_str())), (h, Some("von Hand"), Some("observed")));
    // Wiederholt ändert sich nichts, gesichert wurde einmal.
    assert_eq!(t.s.tidy().await.unwrap(), (0, 0));
    assert_eq!(t.s.backups().await.unwrap().iter().filter(|b| b.kind == "migration").count(), 1);
    assert!(t.inv().await.conflicts().is_empty());
}

#[tokio::test]
async fn tidying_spares_what_was_decided_by_hand() {
    let t = T::new().await;
    let b = t.integration("unifi", "Netz", json!({})).await;
    let base = || client(HOST_MAC, "fels", HOST_MAC, "10.77.20.10");
    let watch = client("0e:00:5e:00:53:53", "uhr", "0e:00:5e:00:53:53", "10.77.20.153");
    let (cam, tab) = (client("12:00:5e:00:53:54", "kamera", "12:00:5e:00:53:54", "10.77.20.154"), client("16:00:5e:00:53:55", "tablet", "16:00:5e:00:53:55", "10.77.20.155"));
    t.sync(b, vec![base(), watch.clone(), cam, tab]).await;
    let (c, p) = (t.get("kamera").await.id, t.get("tablet").await.id);
    t.s.add_page(serde_json::from_value(json!({"title": "Garten", "body": format!("[Kamera](#/geraet/{c})")})).unwrap()).await.unwrap();
    t.s.bulk(serde_json::from_value(json!({"ids": [p], "archived": true})).unwrap()).await.unwrap();
    // Kamera und Tablet fehlen seit drei Tagen. Danach stand der Abgleich, und die Uhr fehlt kurz:
    // Gezählt wird ab dem Fehlen, nicht ab der letzten Meldung.
    for _ in 0..2 {
        t.sync(b, vec![base(), watch.clone()]).await;
    }
    t.age(3 * 24 * HOUR).await;
    for _ in 0..2 {
        t.sync(b, vec![base()]).await;
    }
    assert_eq!(t.s.tidy().await.unwrap(), (0, 0));
    assert!(t.get("uhr").await.interfaces.iter().any(|i| i.mac.as_deref() == Some("0e:00:5e:00:53:53")));
    // Verlinkt und von Hand archiviert: Die Einträge bleiben mit ihrer MAC.
    for (id, mac) in [(c, "12:00:5e:00:53:54"), (p, "16:00:5e:00:53:55")] {
        let e = t.inv().await.entities.iter().find(|e| e.id == id).cloned().expect("bleibt");
        assert!(e.interfaces.iter().any(|i| i.mac.as_deref() == Some(mac)), "{e:?}");
    }
    t.sync(b, vec![base(), watch]).await;
    assert_eq!(t.get("uhr").await.main_address().map(|a| a.state.as_str()), Some("observed"));
}
