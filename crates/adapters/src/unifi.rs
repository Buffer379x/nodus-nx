//! UniFi Network über die offizielle lokale API. Felder: docs/API_CAPABILITIES.md.
use crate::{
    client::{arr, short, text, Shared},
    unraid::{connection, version},
    Client, Diagnosis, Options, Report, Rule, Secret, State, Target,
};
use nodus_core::{ip, mac, Cidr, ObsAddr, ObsInterface, ObsNetwork, Record, Snapshot};
use serde_json::Value;
use std::{
    collections::{HashMap, HashSet},
    net::IpAddr,
    sync::Arc,
};

pub const RULES: &[Rule] = &[
    ("GET", "/v1/info"),
    ("GET", "/v1/sites"),
    ("GET", "/v1/sites/{}/devices"),
    ("GET", "/v1/sites/{}/devices/{}"),
    ("GET", "/v1/sites/{}/clients"),
    ("GET", "/v1/sites/{}/networks"),
    ("GET", "/v1/sites/{}/networks/{}"),
];
const PAGE: usize = 200;

pub fn client(mut t: Target, key: &Secret) -> Shared {
    if t.base.path.is_empty() {
        t.base.path = "/proxy/network/integration".into();
    }
    Arc::new(Client::new(t, RULES, vec![("x-api-key", key.clone())]))
}

/// Alle Seiten. Ändert sich die Gesamtzahl währenddessen, wird einmal neu begonnen.
async fn pages(c: &Client, path: &str, key: &str) -> Result<Vec<Value>, Diagnosis> {
    let limit = PAGE.to_string();
    for _ in 0..2 {
        let (mut out, mut seen, mut total) = (vec![], HashSet::new(), None);
        loop {
            let offset = out.len().to_string();
            let v = c.json("GET", path, &[("offset", &offset), ("limit", &limit)], None).await?;
            let page = v.get("data").and_then(Value::as_array).ok_or_else(|| Diagnosis::Format("data fehlt".into()))?;
            let n = v.get("totalCount").and_then(Value::as_u64).ok_or_else(|| Diagnosis::Format("totalCount fehlt".into()))?;
            if *total.get_or_insert(n) != n || n > 5_000 || page.len() > PAGE {
                break;
            }
            for x in page {
                if !seen.insert(text(x, key).to_string()) {
                    total = None;
                }
            }
            out.extend(page.iter().cloned());
            if total.is_none() || page.is_empty() || out.len() as u64 >= n {
                break;
            }
        }
        if total == Some(out.len() as u64) {
            return Ok(out);
        }
    }
    Err(Diagnosis::Incomplete("Die Liste änderte sich während des Lesens oder war abgeschnitten".into()))
}

/// Fehler, die den ganzen Lauf beenden.
fn fatal(d: &Diagnosis) -> bool {
    !matches!(d, Diagnosis::Forbidden | Diagnosis::NotFound | Diagnosis::Format(_) | Diagnosis::Incomplete(_) | Diagnosis::Status(_))
}

fn soft<T>(r: Result<T, Diagnosis>) -> Result<Result<T, Diagnosis>, Diagnosis> {
    match r {
        Err(e) if fatal(&e) => Err(e),
        r => Ok(r),
    }
}

struct Parts {
    version: String,
    sites: usize,
    devices: Result<Vec<Value>, Diagnosis>,
    /// Gerät → übergeordnetes Gerät
    uplinks: HashMap<String, String>,
    clients: Result<Vec<Value>, Diagnosis>,
    networks: Result<Vec<Value>, Diagnosis>,
}

async fn read(c: &Client, o: &Options) -> Result<Parts, Diagnosis> {
    let info = c.json("GET", "/v1/info", &[], None).await?;
    let version: String = short(text(&info, "applicationVersion")).chars().take(40).collect();
    if version.is_empty() {
        return Err(Diagnosis::Format("applicationVersion fehlt".into()));
    }
    let sites = pages(c, "/v1/sites", "id").await?;
    let site = match (&o.site, sites.as_slice()) {
        (Some(s), l) => l.iter().find(|x| text(x, "internalReference") == s).ok_or_else(|| Diagnosis::Query(format!("Es gibt keine Site mit der Kennung {s}.")))?,
        (None, [one]) => one,
        (None, l) => {
            let names: Vec<String> = l.iter().take(10).map(|x| short(text(x, "internalReference"))).collect();
            return Err(Diagnosis::Query(format!("Der Schlüssel sieht {} Sites. Bitte eine Kennung eintragen: {}", l.len(), names.join(", "))));
        }
    };
    let base = format!("/v1/sites/{}", text(site, "id"));
    let devices = soft(pages(c, &format!("{base}/devices"), "id").await)?;
    let mut uplinks = HashMap::new();
    for d in devices.iter().flatten() {
        let id = text(d, "id");
        match soft(c.json("GET", &format!("{base}/devices/{id}"), &[], None).await)? {
            Ok(x) => {
                if let Some(u) = x.pointer("/uplink/deviceId").and_then(Value::as_str) {
                    uplinks.insert(id.to_string(), u.to_string());
                }
            }
            Err(_) => continue,
        }
    }
    let clients = soft(pages(c, &format!("{base}/clients"), "id").await)?;
    let mut networks = soft(pages(c, &format!("{base}/networks"), "id").await)?;
    if let Ok(l) = &mut networks {
        for n in l.iter_mut().filter(|n| text(n, "management") != "UNMANAGED") {
            if let Ok(x) = soft(c.json("GET", &format!("{base}/networks/{}", text(n, "id")), &[], None).await)? {
                *n = x;
            }
        }
    }
    Ok(Parts { version, sites: sites.len(), devices, uplinks, clients, networks })
}

pub async fn fetch(c: &Client, o: &Options) -> Result<Snapshot, Diagnosis> {
    Ok(snapshot(&read(c, o).await?))
}

/// Nur private Adressen. Ein Gateway meldet unter Umständen seine öffentliche.
fn private(s: &str) -> Option<IpAddr> {
    let a = ip::parse_ip(s).ok()?;
    match a {
        IpAddr::V4(v) => v.is_private() && !v.is_unspecified(),
        IpAddr::V6(v) => v.is_unique_local(),
    }
    .then_some(a)
}

fn addr(v: &Value) -> Option<String> {
    mac::normalize(text(v, "macAddress")).ok().flatten()
}

fn is_mac(s: &str) -> bool {
    matches!(mac::normalize(s), Ok(Some(_)))
}

fn observed(s: &str) -> Vec<ObsAddr> {
    private(s).map(|a| ObsAddr { ip: a.to_string(), scope: "lan".into(), assignment: "unknown".into(), observed: true }).into_iter().collect()
}

fn network(n: &Value) -> Option<(ObsNetwork, Option<IpAddr>)> {
    let v4 = &n["ipv4Configuration"];
    let host = ip::parse_ip(text(v4, "hostIpAddress")).ok()?;
    let len = v4["prefixLength"].as_u64().filter(|l| (8..=32).contains(l))?;
    let cidr: Cidr = Cidr::new(host, u8::try_from(len).ok()?)?;
    let dhcp = &v4["dhcpConfiguration"];
    let range = &dhcp["ipAddressRange"];
    let over = ip::parse_ip(text(dhcp, "gatewayIpAddressOverride")).ok();
    let managed = text(n, "management") == "GATEWAY";
    Some((
        ObsNetwork {
            name: nodus_core::clean(text(n, "name")),
            cidr,
            vlan: n["vlanId"].as_i64().filter(|v| (2..4095).contains(v)),
            gateway: over.or(managed.then_some(host)),
            dhcp: ip::parse_ip(text(range, "start")).ok().zip(ip::parse_ip(text(range, "stop")).ok()),
        },
        managed.then_some(host),
    ))
}

fn snapshot(p: &Parts) -> Snapshot {
    let mut s = Snapshot::default();
    let nets: Vec<_> = p.networks.iter().flatten().filter(|n| n["enabled"].as_bool() != Some(false)).filter_map(network).collect();
    match &p.devices {
        Ok(l) => {
            s.complete.insert("device");
            let has = |d: &Value, f: &str| arr(d, "features").iter().any(|x| x == f);
            let gateways = l.iter().filter(|d| has(d, "gateway")).count();
            for d in l {
                let id = text(d, "id");
                if id.is_empty() {
                    continue;
                }
                let mut r = Record::new("device", id);
                let kind = if has(d, "gateway") {
                    "gateway"
                } else if has(d, "accessPoint") {
                    "ap"
                } else {
                    "switch"
                };
                r.set("name", text(d, "name")).set("kind", kind).set("model", text(d, "model"));
                r.note("firmware", text(d, "firmwareVersion"));
                r.state = if matches!(text(d, "state"), "ONLINE" | "UPDATING") { "online" } else { "offline" }.into();
                r.interfaces.push(ObsInterface { mac: addr(d), medium: "lan".into(), uplink_key: p.uplinks.get(id).cloned(), addresses: observed(text(d, "ipAddress")), ..Default::default() });
                // Das Gateway hat in jedem seiner Netze eine Adresse.
                if kind == "gateway" && gateways == 1 {
                    let own: HashSet<String> = r.interfaces[0].addresses.iter().map(|a| a.ip.clone()).collect();
                    for (n, host) in &nets {
                        if let Some(h) = host.map(|h| h.to_string()).filter(|h| !own.contains(h)) {
                            r.interfaces.push(ObsInterface { name: Some(n.name.clone()), medium: "virtual".into(), addresses: vec![ObsAddr { ip: h, scope: "lan".into(), assignment: "static".into(), observed: false }], ..Default::default() });
                        }
                    }
                }
                s.records.push(r);
            }
        }
        Err(e) => s.gaps.push(format!("Netzwerkgeräte: {}", e.text())),
    }
    match &p.clients {
        Ok(l) => {
            s.complete.insert("client");
            for c in l {
                let wired = text(c, "type") == "WIRED";
                // VPN-Zugänge haben keine MAC und damit keine Identität.
                let (true, Some(m)) = (wired || text(c, "type") == "WIRELESS", addr(c)) else { continue };
                // Die Kennung des Clients ist nicht als dauerhaft beschrieben, die MAC ist es.
                let mut r = Record::new("client", &m);
                let name = text(c, "name");
                if !is_mac(name) {
                    r.set("name", name);
                }
                let up = text(c, "uplinkDeviceId");
                r.interfaces.push(ObsInterface { mac: Some(m), medium: if wired { "lan" } else { "wifi" }.into(), uplink_key: (!up.is_empty()).then(|| up.to_string()), addresses: observed(text(c, "ipAddress")), ..Default::default() });
                s.records.push(r);
            }
        }
        Err(e) => s.gaps.push(format!("Clients: {}", e.text())),
    }
    match &p.networks {
        Ok(_) => s.networks = nets.into_iter().map(|n| n.0).collect(),
        Err(e) => s.gaps.push(format!("Netze: {}", e.text())),
    }
    s
}

pub async fn check(c: &Client, o: &Options) -> Report {
    let mut r = Report::default();
    let p = match read(c, o).await {
        Ok(p) => p,
        Err(e) => {
            r.fail(&e);
            return r.finish();
        }
    };
    connection(&mut r, &c.target().base, c.target().pin.is_some());
    r.version = Some(format!("UniFi Network {}", p.version));
    let v = version(&p.version);
    let (state, note) = if v < (9, 0) {
        (State::Warn, ". Vorausgesetzt ist 9.0 oder neuer")
    } else if v < (10, 1) {
        (State::Info, ". Netze und VLANs gibt es ab 10.0.160")
    } else {
        (State::Ok, "")
    };
    r.add("version", "Version", state, format!("UniFi Network {}{note}", p.version));
    r.add("sites", "Sites", State::Ok, format!("{} sichtbar", p.sites));
    match &p.devices {
        Ok(l) => {
            let n = |f: &str| l.iter().filter(|d| arr(d, "features").iter().any(|x| x == f)).count();
            let public = l.iter().filter(|d| !text(d, "ipAddress").is_empty() && private(text(d, "ipAddress")).is_none()).count();
            r.add("devices", "Netzwerkgeräte", State::Ok, format!("{} gemeldet: Gateway {}, Switch {}, Access Point {}. Uplink bei {}. {public} mit öffentlicher Adresse, sie wird nicht übernommen.", l.len(), n("gateway"), n("switching"), n("accessPoint"), p.uplinks.len()));
        }
        Err(e) => r.add("devices", "Netzwerkgeräte", State::Fail, e.text()),
    }
    match &p.clients {
        Ok(l) => {
            let t = |k: &str| l.iter().filter(|c| text(c, "type") == k).count();
            let macs: Vec<String> = l.iter().filter_map(addr).collect();
            let class = |k: &str| macs.iter().filter(|m| mac::class(m) == k).count();
            let unique = macs.iter().collect::<HashSet<_>>().len();
            let named = l.iter().filter(|c| !text(c, "name").is_empty() && !is_mac(text(c, "name"))).count();
            let ips = l.iter().filter(|c| !text(c, "ipAddress").is_empty()).count();
            r.add("clients", "Clients", State::Ok, format!("{} verbunden: LAN {}, WLAN {}, VPN und Teleport {}. Adresse bei {ips}, Name bei {named}.", l.len(), t("WIRED"), t("WIRELESS"), t("VPN") + t("TELEPORT")));
            r.add("macs", "MAC-Adressen", if unique == macs.len() { State::Ok } else { State::Info }, format!("{} gemeldet, {unique} verschiedene, davon privat {}, virtuell {}.", macs.len(), class("private"), class("virtual")));
        }
        Err(e) => r.add("clients", "Clients", State::Fail, e.text()),
    }
    match &p.networks {
        Ok(l) => r.add("networks", "Netze", State::Ok, format!("{} gemeldet, Subnetz bei {}, DHCP-Bereich bei {}", l.len(), l.iter().filter(|n| network(n).is_some()).count(), l.iter().filter_map(network).filter(|n| n.0.dhcp.is_some()).count())),
        Err(e) => r.add("networks", "Netze", State::Warn, format!("Nicht lesbar, ab 10.0.160 verfügbar. {}", e.text())),
    }
    r.add("rights", "Rechte des Schlüssels", State::Info, "UniFi kennt keine Nur-Lese-Schlüssel. Nodus.nx sendet ausschließlich GET.");
    r.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn parts() -> Parts {
        Parts {
            version: "11.1.61".into(),
            sites: 1,
            devices: Ok(vec![
                json!({"id": "d1", "name": "Tor", "model": "GW-1", "macAddress": "00:00:5E:00:53:01", "ipAddress": "203.0.113.7", "state": "ONLINE", "features": ["gateway", "switching"], "firmwareVersion": "4.1"}),
                json!({"id": "d2", "name": "Verteiler", "model": "SW-8", "macAddress": "00:00:5e:00:53:02", "ipAddress": "10.77.1.2", "state": "OFFLINE", "features": ["switching"]}),
                json!({"id": "d3", "name": "Funk", "model": "AP-1", "macAddress": "00:00:5e:00:53:03", "ipAddress": "10.77.1.3", "state": "ONLINE", "features": ["switching", "accessPoint"]}),
            ]),
            uplinks: [("d2".to_string(), "d1".to_string()), ("d3".to_string(), "d2".to_string())].into(),
            clients: Ok(vec![
                json!({"id": "c1", "type": "WIRED", "name": "Drucker", "macAddress": "00:00:5e:00:53:11", "ipAddress": "10.77.20.11", "uplinkDeviceId": "d2", "access": {"type": "DEFAULT"}}),
                json!({"id": "c2", "type": "WIRELESS", "name": "00:00:5e:00:53:12", "macAddress": "00:00:5e:00:53:12", "uplinkDeviceId": "d3"}),
                json!({"id": "c3", "type": "VPN", "name": "unterwegs", "ipAddress": "10.77.99.2"}),
            ]),
            networks: Ok(vec![
                json!({"id": "n1", "name": "Server", "management": "GATEWAY", "enabled": true, "vlanId": 20, "default": false, "ipv4Configuration": {"hostIpAddress": "10.77.20.1", "prefixLength": 24, "autoScaleEnabled": false, "dhcpConfiguration": {"mode": "SERVER", "ipAddressRange": {"start": "10.77.20.100", "stop": "10.77.20.199"}, "leaseTimeSeconds": 86400}}}),
                json!({"id": "n2", "name": "Standard", "management": "GATEWAY", "enabled": true, "vlanId": 1, "default": true, "ipv4Configuration": {"hostIpAddress": "10.77.1.1", "prefixLength": 24}}),
                json!({"id": "n3", "name": "Fremd", "management": "UNMANAGED", "enabled": true, "vlanId": 40}),
                json!({"id": "n4", "name": "Aus", "management": "GATEWAY", "enabled": false, "vlanId": 50, "ipv4Configuration": {"hostIpAddress": "10.77.50.1", "prefixLength": 24}}),
            ]),
        }
    }

    #[test]
    fn reads_only() {
        assert!(RULES.iter().all(|r| r.0 == "GET" && !r.1.contains("wifi") && !r.1.contains("actions")));
    }

    #[test]
    fn normalizes_everything() {
        let s = snapshot(&parts());
        let get = |k: &str| s.records.iter().find(|r| r.key == k).unwrap();
        let g = get("d1");
        assert_eq!((g.fields["kind"].as_str(), g.fields["model"].as_str(), g.extra["firmware"].as_str()), ("gateway", "GW-1", "4.1"));
        // Öffentliche Adresse bleibt draußen, je Netz eine eigene.
        assert_eq!(g.lan_ips().map(|i| i.to_string()).collect::<Vec<_>>(), ["10.77.20.1", "10.77.1.1"]);
        assert_eq!((get("d2").state.as_str(), get("d2").fields["kind"].as_str(), get("d3").fields["kind"].as_str()), ("offline", "switch", "ap"));
        assert_eq!(get("d3").interfaces[0].uplink_key.as_deref(), Some("d2"));
        let c = get("00:00:5e:00:53:11");
        assert_eq!((c.fields["name"].as_str(), c.interfaces[0].medium.as_str(), c.interfaces[0].uplink_key.as_deref()), ("Drucker", "lan", Some("d2")));
        let w = get("00:00:5e:00:53:12");
        assert!(!w.fields.contains_key("name") && w.interfaces[0].addresses.is_empty());
        assert_eq!(s.records.len(), 5, "VPN hat keine Identität");
        assert_eq!(s.networks.iter().map(|n| (n.name.as_str(), n.vlan, n.gateway.unwrap().to_string(), n.dhcp.is_some())).collect::<Vec<_>>(), [("Server", Some(20), "10.77.20.1".into(), true), ("Standard", None, "10.77.1.1".into(), false)]);
        assert!(s.gaps.is_empty() && s.complete.len() == 2);
    }

    #[test]
    fn partial_answers_are_not_complete() {
        let mut p = parts();
        p.clients = Err(Diagnosis::Incomplete("x".into()));
        p.networks = Err(Diagnosis::NotFound);
        let s = snapshot(&p);
        assert!(!s.complete.contains("client") && s.complete.contains("device") && s.gaps.len() == 2);
        // Ohne Netze kennt das Gateway keine Adressen, und das ist kein Fehler.
        assert!(s.networks.is_empty());
    }

    /// Liefert je Anfrage die nächste vorbereitete Antwort.
    async fn serve(answers: Vec<Value>) -> Shared {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        tokio::spawn(async move {
            let mut it = answers.into_iter();
            while let Ok((mut s, _)) = l.accept().await {
                let mut b = [0u8; 4096];
                let _ = s.read(&mut b).await;
                let a = it.next().unwrap_or(Value::Null).to_string();
                let _ = s.write_all(format!("HTTP/1.1 200 OK\r\nconnection: close\r\ncontent-length: {}\r\n\r\n{a}", a.len()).as_bytes()).await;
            }
        });
        client(Target { base: crate::BaseUrl::parse(&url).unwrap(), pin: None, policy: crate::Policy::with_loopback(), timeout: std::time::Duration::from_secs(2) }, &Secret::new("x"))
    }

    fn page(ids: std::ops::Range<usize>, total: usize) -> Value {
        json!({"offset": 0, "limit": 200, "count": ids.len(), "totalCount": total, "data": ids.map(|i| json!({"id": format!("c{i}")})).collect::<Vec<_>>()})
    }

    #[tokio::test]
    async fn pagination() {
        let p = "/v1/sites/a/clients";
        let c = serve(vec![page(0..200, 250), page(200..250, 250)]).await;
        assert_eq!(pages(&c, p, "id").await.unwrap().len(), 250);
        // Gesamtzahl ändert sich: einmal von vorn.
        let c = serve(vec![page(0..200, 250), page(200..249, 249), page(0..200, 249), page(200..249, 249)]).await;
        assert_eq!(pages(&c, p, "id").await.unwrap().len(), 249);
        // Abgeschnitten, auch beim zweiten Mal.
        let c = serve(vec![page(0..200, 250), page(0..0, 250), page(0..200, 250), page(0..0, 250)]).await;
        assert_eq!(pages(&c, p, "id").await.unwrap_err().code(), "incomplete");
        // Doppelte Einträge heißen, dass die Liste verrutscht ist.
        let c = serve(vec![page(0..200, 250), page(199..249, 250), page(0..200, 250), page(200..250, 250)]).await;
        assert_eq!(pages(&c, p, "id").await.unwrap().len(), 250);
        let c = serve(vec![page(0..0, 0)]).await;
        assert!(pages(&c, p, "id").await.unwrap().is_empty());
        let c = serve(vec![json!({"x": 1})]).await;
        assert_eq!(pages(&c, p, "id").await.unwrap_err().code(), "format");
    }
}
