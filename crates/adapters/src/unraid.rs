//! Unraid über die eingebaute GraphQL-API. Felder: docs/API_CAPABILITIES.md.
use crate::{
    client::{arr, short, text, Shared},
    BaseUrl, Client, Diagnosis, Options, Report, Rule, Secret, State, Target,
};
use nodus_core::{ip, mac, Cidr, ObsAddr, ObsInterface, ObsNetwork, Record, Snapshot};
use serde_json::{json, Value};
use std::{collections::{HashMap, HashSet}, net::IpAddr, sync::Arc};

pub const RULES: &[Rule] = &[("POST", "/graphql")];

/// Alle Abfragen dieses Adapters. Andere sendet er nicht.
pub const QUERIES: [&str; 9] = [BASE, SERVER, NICS_VLAN, NICS, CONTAINERS, NETWORKS, VMS, DISKS, ARRAY];
const BASE: &str = "query { info { os { hostname } versions { core { unraid api } } baseboard { manufacturer model } system { manufacturer model } } }";
const SERVER: &str = "query { server { name lanip } }";
const NICS_VLAN: &str = "query { info { networkInterfaces { name macAddress vlanId virtual internal operstate ipv4Addresses { address netmask } ipv6Addresses { address prefixLength } } } }";
const NICS: &str = "query { info { networkInterfaces { name macAddress virtual internal operstate ipv4Addresses { address netmask } ipv6Addresses { address prefixLength } } } }";
const CONTAINERS: &str = "query { docker { containers { id names image state labels ports { ip privatePort publicPort type } hostConfig { networkMode } networkSettings } } }";
const NETWORKS: &str = "query { docker { networks { name driver ipam options } } }";
const VMS: &str = "query { vms { domains { id name state } } }";
const DISKS: &str = "query { disks { device type name vendor size firmwareRevision serialNum interfaceType smartStatus } }";
const ARRAY: &str = "query { array { parities { idx name device size status type } disks { idx name device size status type comment fsType rotational } caches { idx name device size status type comment fsType rotational } } }";

pub fn client(t: Target, key: &Secret) -> Shared {
    Arc::new(Client::new(t, RULES, vec![("x-api-key", key.clone())]))
}

async fn query(c: &Client, q: &'static str) -> Result<Value, Diagnosis> {
    let v = c.json("POST", "/graphql", &[], Some(&json!({ "query": q }))).await?;
    if let Some(e) = v.get("errors").and_then(|e| e.get(0)) {
        return Err(match e.pointer("/extensions/code").and_then(Value::as_str) {
            Some("UNAUTHENTICATED") => Diagnosis::Unauthorized,
            Some("FORBIDDEN") => Diagnosis::Forbidden,
            _ => Diagnosis::Query(short(text(e, "message"))),
        });
    }
    v.get("data").filter(|d| d.is_object()).cloned().ok_or_else(|| Diagnosis::Format("ohne data".into()))
}

/// Fehler, die den ganzen Lauf beenden und nicht nur einen Teil.
fn fatal(d: &Diagnosis) -> bool {
    !matches!(d, Diagnosis::Forbidden | Diagnosis::Query(_) | Diagnosis::Format(_))
}

struct Parts {
    base: Value,
    server: Option<Value>,
    nics: Result<Value, Diagnosis>,
    containers: Result<Value, Diagnosis>,
    networks: Result<Value, Diagnosis>,
    vms: Result<Value, Diagnosis>,
    disks: Option<Result<(Value, Value), Diagnosis>>,
}

/// `list` ist der Ort der Liste. Fehlt sie, ist der Teil unlesbar und nicht leer.
async fn part(c: &Client, q: &'static str, list: &str) -> Result<Result<Value, Diagnosis>, Diagnosis> {
    match query(c, q).await {
        Err(e) if fatal(&e) => Err(e),
        Ok(v) if !list.is_empty() && !v.pointer(list).is_some_and(Value::is_array) => Ok(Err(Diagnosis::Format(format!("{} fehlt", &list[1..])))),
        r => Ok(r),
    }
}

async fn read(c: &Client, o: &Options) -> Result<Parts, Diagnosis> {
    let base = query(c, BASE).await?;
    let server = part(c, SERVER, "").await?.ok();
    let mut nics = part(c, NICS_VLAN, "/info/networkInterfaces").await?;
    if matches!(nics, Err(Diagnosis::Query(_))) {
        nics = part(c, NICS, "/info/networkInterfaces").await?;
    }
    let containers = part(c, CONTAINERS, "/docker/containers").await?;
    let networks = part(c, NETWORKS, "/docker/networks").await?;
    let vms = part(c, VMS, "/vms/domains").await?;
    let disks = if o.disks {
        let d = part(c, DISKS, "/disks").await?;
        let a = part(c, ARRAY, "/array/disks").await?;
        Some(d.and_then(|d| a.map(|a| (d, a))))
    } else {
        None
    };
    Ok(Parts { base, server, nics, containers, networks, vms, disks })
}

pub async fn fetch(c: &Client, o: &Options) -> Result<Snapshot, Diagnosis> {
    Ok(snapshot(&read(c, o).await?))
}

fn snapshot(p: &Parts) -> Snapshot {
    let mut s = Snapshot::default();
    let host = host(p);
    let lan = lan_ip(p, &host);
    s.records.push(host);
    s.complete.insert("host");
    let mut gap = |what: &str, e: &Diagnosis| s.gaps.push(format!("{what}: {}", e.text()));
    if let Err(e) = &p.nics {
        gap("Schnittstellen", e);
    }
    let drivers = match &p.networks {
        Ok(v) => {
            s.networks = networks(v);
            drivers(v)
        }
        Err(e) => {
            gap("Docker-Netze", e);
            HashMap::new()
        }
    };
    match &p.containers {
        Ok(v) => {
            s.records.extend(containers(v, &drivers, lan));
            s.complete.insert("container");
        }
        Err(e) => gap("Container", e),
    }
    match &p.vms {
        Ok(v) => {
            s.records.extend(vms(v));
            s.complete.insert("vm");
        }
        Err(e) => gap("VMs", e),
    }
    match &p.disks {
        Some(Ok((d, a))) => {
            s.records.extend(disks(d, a));
            s.complete.insert("disk");
        }
        Some(Err(e)) => gap("Datenträger", e),
        None => {}
    }
    s
}

fn first<'a>(list: &[&'a str]) -> &'a str {
    // Platzhalter der Hersteller sind kein Wert.
    list.iter().copied().find(|s| !s.trim().is_empty() && !["to be filled by o.e.m.", "system manufacturer", "system product name", "default string", "unknown", "none"].contains(&s.trim().to_lowercase().as_str())).unwrap_or_default()
}

fn host(p: &Parts) -> Record {
    let info = &p.base["info"];
    let (sys, board) = (&info["system"], &info["baseboard"]);
    let mut r = Record::new("host", "host");
    let hostname = text(&info["os"], "hostname");
    r.set("name", first(&[p.server.as_ref().map_or("", |s| text(&s["server"], "name")), hostname]))
        .set("hostname", hostname)
        .set("kind", "server")
        .set("vendor", first(&[text(sys, "manufacturer"), text(board, "manufacturer")]))
        .set("model", first(&[text(sys, "model"), text(board, "model")]));
    let version = text(&info["versions"]["core"], "unraid");
    r.set("os", if version.is_empty() { "Unraid".into() } else { format!("Unraid {version}") });
    if let Ok(n) = &p.nics {
        r.interfaces = nics(n);
    }
    if r.interfaces.iter().all(|i| i.addresses.is_empty())
        && let Some(ip) = p.server.as_ref().and_then(|s| text(&s["server"], "lanip").parse::<IpAddr>().ok())
    {
        r.interfaces.push(ObsInterface { medium: "lan".into(), addresses: vec![lan(ip)], ..Default::default() });
    }
    r
}

fn lan(ip: IpAddr) -> ObsAddr {
    ObsAddr { ip: ip.to_string(), scope: "lan".into(), assignment: "unknown".into(), observed: true }
}

fn lan_ip(p: &Parts, host: &Record) -> Option<IpAddr> {
    p.server.as_ref().and_then(|s| text(&s["server"], "lanip").parse().ok()).or_else(|| host.lan_ips().find(IpAddr::is_ipv4))
}

/// Echte Schnittstellen des Hosts. Bond, Bridge und Karte teilen sich eine MAC und werden zu einer.
fn nics(v: &Value) -> Vec<ObsInterface> {
    const SKIP: [&str; 10] = ["lo", "docker", "veth", "virbr", "vnet", "br-", "shim", "tunl", "wg", "tailscale"];
    let mut out: Vec<ObsInterface> = vec![];
    for n in arr(&v["info"], "networkInterfaces").iter().take(256) {
        let name = text(n, "name");
        if n["internal"].as_bool() == Some(true) || SKIP.iter().any(|s| name.starts_with(s)) {
            continue;
        }
        let Ok(Some(mac)) = mac::normalize(text(n, "macAddress")) else { continue };
        if mac == "00:00:00:00:00:00" {
            continue;
        }
        let usable = |a: &IpAddr| !a.is_loopback() && !a.is_unspecified() && !matches!(a, IpAddr::V6(x) if x.segments()[0] & 0xffc0 == 0xfe80);
        let addresses: Vec<ObsAddr> =
            arr(n, "ipv4Addresses").iter().chain(arr(n, "ipv6Addresses")).filter_map(|a| text(a, "address").split('/').next()?.parse::<IpAddr>().ok()).filter(usable).map(lan).collect();
        match out.iter_mut().find(|i| i.mac.as_deref() == Some(&mac)) {
            Some(i) => {
                if i.addresses.is_empty() && !addresses.is_empty() {
                    i.name = Some(name.into());
                }
                for a in addresses {
                    if !i.addresses.contains(&a) {
                        i.addresses.push(a);
                    }
                }
            }
            None => out.push(ObsInterface { name: Some(name.into()), mac: Some(mac), medium: "lan".into(), uplink_key: None, addresses }),
        }
    }
    out
}

fn drivers(v: &Value) -> HashMap<String, String> {
    arr(&v["docker"], "networks").iter().map(|n| (text(n, "name").into(), text(n, "driver").into())).collect()
}

/// Nur Netze mit eigenen Adressen im LAN. Interne Docker-Netze gehören nicht in die Netzliste.
fn networks(v: &Value) -> Vec<ObsNetwork> {
    let mut out = vec![];
    for n in arr(&v["docker"], "networks").iter().filter(|n| matches!(text(n, "driver"), "macvlan" | "ipvlan")) {
        let parent = text(&n["options"], "parent");
        let vlan = parent.rsplit_once('.').and_then(|(_, v)| v.parse().ok()).filter(|v| (1..=4094).contains(v));
        for c in arr(&n["ipam"], "Config") {
            if let Ok(cidr) = text(c, "Subnet").parse::<Cidr>() {
                let gateway = ip::parse_ip(text(c, "Gateway")).ok().filter(|g| cidr.contains(*g));
                out.push(ObsNetwork { name: format!("Docker {}", text(n, "name")), cidr, vlan, gateway, dhcp: None });
            }
        }
    }
    out
}

pub(crate) struct Ctx<'a> {
    pub drivers: &'a HashMap<String, String>,
    pub host_ip: Option<IpAddr>,
}

/// Schnittstellen eines Containers aus `NetworkSettings.Networks`, wie Docker sie meldet.
pub(crate) fn container_interfaces(settings: &Value, mode: &str, running: bool, c: &Ctx) -> Vec<ObsInterface> {
    if mode == "host" {
        return c.host_ip.map(|ip| ObsInterface { name: Some("host".into()), medium: "virtual".into(), addresses: vec![ObsAddr { ip: ip.to_string(), scope: "host_shared".into(), assignment: "unknown".into(), observed: running }], ..Default::default() }).into_iter().collect();
    }
    if mode == "none" || mode.starts_with("container:") {
        return vec![];
    }
    let mut out = vec![];
    for (name, n) in settings.get("Networks").and_then(Value::as_object).into_iter().flatten() {
        let own = matches!(c.drivers.get(name).map(String::as_str), Some("macvlan" | "ipvlan"));
        let scope = if own { "lan" } else { "docker_internal" };
        let cfg = |k: &str| n.pointer(&format!("/IPAMConfig/{k}")).and_then(Value::as_str).and_then(|s| s.parse::<IpAddr>().ok());
        let mut addresses = vec![];
        for (live, fixed) in [("IPAddress", "IPv4Address"), ("GlobalIPv6Address", "IPv6Address")] {
            let fix = cfg(fixed);
            match text(n, live).parse::<IpAddr>().ok().filter(|_| running) {
                Some(a) => addresses.push(ObsAddr { ip: a.to_string(), scope: scope.into(), assignment: if fix == Some(a) { "static" } else { "unknown" }.into(), observed: true }),
                // Feste Adresse eines gestoppten Containers bleibt belegt.
                None => addresses.extend(fix.map(|a| ObsAddr { ip: a.to_string(), scope: scope.into(), assignment: "static".into(), observed: false })),
            }
        }
        // Die MAC eines internen Netzes sagt im LAN nichts.
        let mac = if own { mac::normalize(text(n, "MacAddress")).ok().flatten() } else { None };
        if !addresses.is_empty() || mac.is_some() {
            out.push(ObsInterface { name: Some(name.clone()), mac, medium: "virtual".into(), uplink_key: None, addresses });
        }
    }
    out
}

/// Einzelne Veröffentlichung eines Ports.
pub(crate) struct Port {
    pub public: Option<u64>,
    pub private: u64,
    pub proto: String,
}

pub(crate) fn port_text(list: &[Port]) -> String {
    let mut v: Vec<(u64, u64, String)> = list.iter().filter_map(|p| Some((p.public?, p.private, p.proto.to_lowercase()))).collect();
    v.sort();
    v.dedup();
    v.iter().map(|(a, b, t)| if t == "tcp" { format!("{a}:{b}") } else { format!("{a}:{b}/{t}") }).collect::<Vec<_>>().join(", ")
}

/// Löst `http://[IP]:[PORT:8080]/pfad` auf. Eigene Adresse vor der des Hosts.
pub(crate) fn webui(template: &str, own: Option<IpAddr>, host: Option<IpAddr>, ports: &[Port], bridge: bool) -> Option<String> {
    let t = template.trim();
    let mut out = t.to_string();
    if t.contains("[IP]") {
        let ip = own.or(host)?;
        out = out.replace("[IP]", &if ip.is_ipv6() { format!("[{ip}]") } else { ip.to_string() });
    }
    if let (Some(a), Some(len)) = (out.find("[PORT:"), out.find("[PORT:").and_then(|a| out[a..].find(']'))) {
        let inner: u64 = out[a + 6..a + len].parse().ok()?;
        let port = if bridge && own.is_none() { ports.iter().find(|p| p.private == inner).and_then(|p| p.public).unwrap_or(inner) } else { inner };
        out.replace_range(a..=a + len, &port.to_string());
    }
    let l = out.to_ascii_lowercase();
    ((l.starts_with("http://") || l.starts_with("https://")) && !out.chars().any(|c| c.is_whitespace() || c.is_control() || matches!(c, '"' | '<' | '>'))).then_some(out)
}

fn containers(v: &Value, drivers: &HashMap<String, String>, host_ip: Option<IpAddr>) -> Vec<Record> {
    let list = arr(&v["docker"], "containers");
    let name_of = |c: &Value| c.pointer("/names/0").and_then(Value::as_str).unwrap_or_default().trim_start_matches('/').to_string();
    let by_id: HashMap<&str, &Value> = list.iter().map(|x| (text(x, "id").rsplit(':').next().unwrap_or_default(), x)).collect();
    let (mut out, mut seen): (Vec<Record>, _) = (vec![], HashSet::new());
    for c in list {
        let name = name_of(c);
        if name.is_empty() || !seen.insert(name.clone()) {
            continue;
        }
        let running = text(c, "state") == "RUNNING";
        let mode = text(&c["hostConfig"], "networkMode");
        let ports: Vec<Port> = arr(c, "ports").iter().filter_map(|p| Some(Port { public: p["publicPort"].as_u64(), private: p["privatePort"].as_u64()?, proto: text(p, "type").into() })).collect();
        let mut r = Record::new("container", &name);
        r.host = Some("host".into());
        r.state = if running { "online" } else { "stopped" }.into();
        r.interfaces = container_interfaces(&c["networkSettings"], mode, running, &Ctx { drivers, host_ip });
        let shown = match mode.strip_prefix("container:") {
            Some(id) => by_id.get(id).map_or_else(|| "container".into(), |x| format!("container:{}", name_of(x))),
            None => mode.to_string(),
        };
        r.set("name", &name).set("kind", "container").set("image", text(c, "image")).set("netmode", shown).set("ports", port_text(&ports));
        let own = r.lan_ips().next();
        let bridge = !matches!(drivers.get(mode).map(String::as_str), Some("macvlan" | "ipvlan" | "host")) && mode != "host";
        if let Some(u) = c.pointer("/labels/net.unraid.docker.webui").and_then(Value::as_str).and_then(|t| webui(t, own, host_ip, &ports, bridge)) {
            r.set("url", u);
        }
        if let Some(p) = c.pointer("/labels/com.docker.compose.project").and_then(Value::as_str) {
            r.note("project", p);
        }
        out.push(r);
    }
    out
}

fn vms(v: &Value) -> Vec<Record> {
    arr(&v["vms"], "domains")
        .iter()
        .filter_map(|d| {
            let id = text(d, "id").rsplit(':').next().filter(|s| !s.is_empty())?;
            let mut r = Record::new("vm", id);
            r.host = Some("host".into());
            r.state = if matches!(text(d, "state"), "RUNNING" | "IDLE") { "online" } else { "stopped" }.into();
            r.set("name", first(&[text(d, "name"), id])).set("kind", "vm");
            Some(r)
        })
        .collect()
}

/// Laufwerke mit ihrem Platz im Array, verbunden über den Gerätenamen.
fn disks(d: &Value, a: &Value) -> Vec<Record> {
    let slots: Vec<&Value> = ["parities", "disks", "caches"].iter().flat_map(|k| arr(&a["array"], k)).collect();
    arr(d, "disks")
        .iter()
        .filter_map(|x| {
            let dev = text(x, "device").trim_start_matches("/dev/");
            let serial = text(x, "serialNum").trim();
            let key = if serial.is_empty() { dev } else { serial };
            if key.is_empty() {
                return None;
            }
            let slot = slots.iter().find(|s| !text(s, "device").is_empty() && text(s, "device") == dev);
            let mut r = Record::new("disk", key);
            r.host = Some("host".into());
            let name = slot.map_or("", |s| text(s, "name"));
            r.set("name", first(&[name, text(x, "name"), dev])).set("kind", "disk").set("vendor", text(x, "vendor")).set("model", text(x, "name"));
            r.note("serial", serial).note("firmware", text(x, "firmwareRevision")).note("interface", text(x, "interfaceType")).note("device", dev).note("smart", text(x, "smartStatus"));
            if let Some(b) = x["size"].as_f64().filter(|b| *b > 0.0) {
                r.note("size", format!("{b:.0}"));
            }
            r.note("media", text(x, "type"));
            if let Some(s) = slot {
                r.note("slot", text(s, "type")).note("slot_status", text(s, "status")).note("fs", text(s, "fsType")).note("comment", text(s, "comment"));
            }
            Some(r)
        })
        .collect()
}

pub async fn check(c: &Client, o: &Options) -> Report {
    let mut r = Report::default();
    let p = match read(c, &Options { disks: o.disks, ..Options::default() }).await {
        Ok(p) => p,
        Err(e) => {
            r.fail(&e);
            return r.finish();
        }
    };
    connection(&mut r, &c.target().base, c.target().pin.is_some());
    let core = &p.base["info"]["versions"]["core"];
    let (unraid, api) = (text(core, "unraid"), text(core, "api"));
    r.version = Some(format!("Unraid {unraid}, API {api}"));
    let old = version(api) < (4, 25);
    r.add("version", "Versionen", if old { State::Warn } else { State::Ok }, format!("Unraid {unraid}, API {api}{}", if old { ". Vorausgesetzt ist API 4.25 oder neuer" } else { "" }));
    match &p.nics {
        Ok(v) => {
            let l = arr(&v["info"], "networkInterfaces");
            let n = |f: &dyn Fn(&str) -> bool| l.iter().filter(|x| f(text(x, "name"))).count();
            let vlan = l.iter().filter(|x| x["vlanId"].as_i64().is_some()).count();
            r.add("nics", "Schnittstellen des Hosts", State::Ok, format!("{} gemeldet, davon Bond {}, Bridge {}, mit VLAN-ID {vlan}. Verwendet werden {}.", l.len(), n(&|s| s.starts_with("bond")), n(&|s| s.starts_with("br")), nics(v).len()));
        }
        Err(e) => r.add("nics", "Schnittstellen des Hosts", State::Warn, format!("Nicht lesbar, ab API 4.32 verfügbar. {}", e.text())),
    }
    if p.server.is_none() {
        r.add("server", "Adresse des Hosts", State::Info, "Die Abfrage des Servers ist nicht erlaubt, die Adresse kommt aus den Schnittstellen.");
    }
    match &p.containers {
        Ok(v) => {
            let l = arr(&v["docker"], "containers");
            let stopped: Vec<&Value> = l.iter().filter(|x| text(x, "state") != "RUNNING").collect();
            let nets = |x: &Value| x.pointer("/networkSettings/Networks").and_then(Value::as_object).is_some_and(|m| !m.is_empty());
            let fixed = stopped.iter().filter(|x| x.pointer("/networkSettings/Networks").and_then(Value::as_object).is_some_and(|m| m.values().any(|n| n.pointer("/IPAMConfig/IPv4Address").is_some()))).count();
            r.add("containers", "Container", State::Ok, format!("{} gemeldet, {} gestoppt. Netze stehen bei {} von {} laufenden und {} von {} gestoppten, feste Adresse bei {fixed} gestoppten.", l.len(), stopped.len(), l.iter().filter(|x| text(x, "state") == "RUNNING" && nets(x)).count(), l.len() - stopped.len(), stopped.iter().filter(|x| nets(x)).count(), stopped.len()));
        }
        Err(e) => r.add("containers", "Container", State::Fail, format!("Recht DOCKER:READ_ANY nötig. {}", e.text())),
    }
    match &p.networks {
        Ok(v) => {
            let mut n: HashMap<&str, usize> = HashMap::new();
            for x in arr(&v["docker"], "networks") {
                *n.entry(text(x, "driver")).or_default() += 1;
            }
            let mut t: Vec<String> = n.iter().map(|(k, c)| format!("{k} {c}")).collect();
            t.sort();
            r.add("networks", "Docker-Netze", State::Ok, t.join(", "));
        }
        Err(e) => r.add("networks", "Docker-Netze", State::Warn, format!("Ohne sie ist unklar, welche Adressen im LAN liegen. {}", e.text())),
    }
    match &p.vms {
        Ok(v) => r.add("vms", "Virtuelle Maschinen", State::Ok, format!("{} gemeldet", arr(&v["vms"], "domains").len())),
        Err(e) => r.add("vms", "Virtuelle Maschinen", State::Warn, format!("Nicht lesbar. Recht VMS:READ_ANY nötig, oder der VM-Dienst ist aus. {}", e.text())),
    }
    match &p.disks {
        Some(Ok((d, a))) => {
            let l = disks(d, a);
            r.add("disks", "Disks", State::Ok, format!("{} gemeldet, {} mit Platz im Array, {} mit Seriennummer", l.len(), l.iter().filter(|x| x.extra.contains_key("slot")).count(), l.iter().filter(|x| x.extra.contains_key("serial")).count()));
        }
        Some(Err(e)) => r.add("disks", "Disks", State::Warn, format!("Rechte ARRAY und DISK lesend nötig. {}", e.text())),
        None => {}
    }
    r.finish()
}

pub(crate) fn connection(r: &mut Report, b: &BaseUrl, pinned: bool) {
    let (s, t) = match (b.https, pinned) {
        (true, true) => (State::Ok, "Verschlüsselt, Zertifikat über hinterlegten Fingerabdruck geprüft"),
        (true, false) => (State::Ok, "Verschlüsselt, Zertifikat von bekannter Stelle"),
        (false, _) => (State::Warn, "Nicht verschlüsselt (HTTP). Der Schlüssel ist im Netz mitlesbar"),
    };
    r.add("connection", "Verbindung", s, t);
}

/// Haupt- und Nebenversion aus Texten wie `4.32.1+abc`.
pub(crate) fn version(s: &str) -> (u32, u32) {
    let mut p = s.trim_start_matches('v').split('.').map(|x| x.chars().take_while(char::is_ascii_digit).collect::<String>().parse().unwrap_or(0));
    (p.next().unwrap_or(0), p.next().unwrap_or(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts() -> Parts {
        Parts {
            base: json!({"info": {"os": {"hostname": "fels"}, "versions": {"core": {"unraid": "7.2.0", "api": "4.32.1"}}, "baseboard": {"manufacturer": "Beispielwerk", "model": "B-1"}, "system": {"manufacturer": "To Be Filled By O.E.M.", "model": ""}}}),
            server: Some(json!({"server": {"name": "Fels", "lanip": "10.77.20.10"}})),
            nics: Ok(json!({"info": {"networkInterfaces": [
                {"name": "lo", "macAddress": "00:00:00:00:00:00", "internal": true, "ipv4Addresses": [{"address": "127.0.0.1"}], "ipv6Addresses": []},
                {"name": "eth0", "macAddress": "00:00:5E:00:53:10", "internal": false, "ipv4Addresses": [], "ipv6Addresses": []},
                {"name": "br0", "macAddress": "00:00:5e:00:53:10", "internal": false, "ipv4Addresses": [{"address": "10.77.20.10"}], "ipv6Addresses": [{"address": "fe80::1"}, {"address": "fd77:20::10"}]},
                {"name": "br0.33", "macAddress": "00:00:5e:00:53:10", "vlanId": 33, "ipv4Addresses": [{"address": "10.77.33.10"}], "ipv6Addresses": []},
                {"name": "docker0", "macAddress": "02:42:00:00:53:01", "ipv4Addresses": [{"address": "172.17.0.1"}], "ipv6Addresses": []}]}})),
            networks: Ok(json!({"docker": {"networks": [
                {"name": "bridge", "driver": "bridge", "ipam": {"Config": [{"Subnet": "172.17.0.0/16"}]}, "options": {}},
                {"name": "br0", "driver": "macvlan", "ipam": {"Config": [{"Subnet": "10.77.20.0/24", "Gateway": "10.77.20.1"}]}, "options": {"parent": "br0"}},
                {"name": "br0.33", "driver": "ipvlan", "ipam": {"Config": [{"Subnet": "10.77.33.0/24", "Gateway": "10.77.33.1"}]}, "options": {"parent": "br0.33"}},
                {"name": "host", "driver": "host", "ipam": {"Config": []}, "options": {}}]}})),
            containers: Ok(json!({"docker": {"containers": [
                {"id": "s:c1", "names": ["/medien"], "image": "bild/medien:1", "state": "RUNNING", "labels": {"net.unraid.docker.webui": "http://[IP]:[PORT:8096]/web", "geheim.token": "nicht-lesen"}, "ports": [], "hostConfig": {"networkMode": "br0"}, "networkSettings": {"Networks": {"br0": {"IPAMConfig": {"IPv4Address": "10.77.20.31"}, "IPAddress": "10.77.20.31", "MacAddress": "02:42:0a:4d:14:1f"}}}},
                {"id": "s:c2", "names": ["/fotos"], "image": "bild/fotos:2", "state": "EXITED", "labels": {}, "ports": [], "hostConfig": {"networkMode": "br0.33"}, "networkSettings": {"Networks": {"br0.33": {"IPAMConfig": {"IPv4Address": "10.77.33.40"}, "IPAddress": "", "MacAddress": ""}}}},
                {"id": "s:c3", "names": ["/proxy"], "image": "bild/proxy", "state": "RUNNING", "labels": {"net.unraid.docker.webui": "http://[IP]:[PORT:80]/"}, "ports": [{"privatePort": 80, "publicPort": 8080, "type": "TCP"}, {"privatePort": 80, "publicPort": 8080, "type": "TCP"}, {"privatePort": 53, "publicPort": 53, "type": "UDP"}, {"privatePort": 9, "publicPort": null, "type": "TCP"}], "hostConfig": {"networkMode": "bridge"}, "networkSettings": {"Networks": {"bridge": {"IPAMConfig": null, "IPAddress": "172.17.0.5", "MacAddress": "02:42:ac:11:00:05"}}}},
                {"id": "s:c4", "names": ["/metrik"], "image": "bild/metrik", "state": "RUNNING", "labels": {"net.unraid.docker.webui": "javascript:alert(1)"}, "ports": [], "hostConfig": {"networkMode": "host"}, "networkSettings": {"Networks": {"host": {"IPAddress": ""}}}},
                {"id": "s:c5", "names": ["/neben"], "image": "bild/neben", "state": "RUNNING", "labels": null, "ports": [], "hostConfig": {"networkMode": "container:c3"}, "networkSettings": {"Networks": {}}}]}})),
            vms: Ok(json!({"vms": {"domains": [{"id": "s:uuid-1", "name": "fenster", "state": "RUNNING"}, {"id": "s:uuid-2", "name": "alt", "state": "SHUTOFF"}]}})),
            disks: Some(Ok((
                json!({"disks": [{"device": "/dev/sdb", "type": "HD", "name": "HD-4000", "vendor": "Beispielwerk", "size": 4e12, "firmwareRevision": "1A", "serialNum": "S77-1", "interfaceType": "SATA", "smartStatus": "OK"}, {"device": "/dev/sdz", "name": "Stick", "serialNum": "", "size": 0.0}]}),
                json!({"array": {"parities": [], "disks": [{"idx": 1, "name": "disk1", "device": "sdb", "type": "DATA", "status": "DISK_OK", "comment": "Filme", "fsType": "xfs"}], "caches": []}}),
            ))),
        }
    }

    #[test]
    fn reads_only() {
        for q in QUERIES {
            assert!(q.starts_with("query {") && !q.contains("mutation") && !q.contains("subscription"), "{q}");
            assert_eq!(q.matches('{').count(), q.matches('}').count());
            for bad in ["webUiUrl", "apikey", "temp", "owner", "wanip", "env", "remoteurl"] {
                assert!(!q.split(|c: char| !c.is_alphanumeric()).any(|w| w == bad), "{bad}");
            }
        }
        assert_eq!(RULES, [("POST", "/graphql")]);
    }

    #[test]
    fn normalizes_everything() {
        let s = snapshot(&parts());
        let get = |k: &str| s.records.iter().find(|r| r.key == k).unwrap();
        let h = get("host");
        assert_eq!((h.fields["name"].as_str(), h.fields["os"].as_str(), h.fields["vendor"].as_str(), h.fields["model"].as_str()), ("Fels", "Unraid 7.2.0", "Beispielwerk", "B-1"));
        assert_eq!(h.interfaces.len(), 1, "gleiche MAC wird zu einer Schnittstelle");
        assert_eq!(h.interfaces[0].addresses.iter().map(|a| a.ip.as_str()).collect::<Vec<_>>(), ["10.77.20.10", "fd77:20::10", "10.77.33.10"]);
        let m = get("medien");
        assert_eq!((m.state.as_str(), m.fields["url"].as_str(), m.fields["netmode"].as_str()), ("online", "http://10.77.20.31:8096/web", "br0"));
        assert_eq!((m.interfaces[0].mac.as_deref(), m.interfaces[0].addresses[0].assignment.as_str()), (Some("02:42:0a:4d:14:1f"), "static"));
        let f = get("fotos");
        assert_eq!((f.state.as_str(), f.interfaces[0].addresses[0].observed, f.interfaces[0].mac.clone()), ("stopped", false, None));
        let p = get("proxy");
        assert_eq!((p.fields["ports"].as_str(), p.fields["url"].as_str(), p.interfaces[0].addresses[0].scope.as_str(), p.interfaces[0].mac.clone()), ("53:53/udp, 8080:80", "http://10.77.20.10:8080/", "docker_internal", None));
        let x = get("metrik");
        assert_eq!((x.interfaces[0].addresses[0].scope.as_str(), x.fields.get("url")), ("host_shared", None));
        assert_eq!((get("neben").fields["netmode"].as_str(), get("neben").interfaces.len()), ("container:proxy", 0));
        assert_eq!((get("uuid-1").state.as_str(), get("uuid-2").state.as_str()), ("online", "stopped"));
        let d = get("S77-1");
        assert_eq!((d.fields["name"].as_str(), d.fields["model"].as_str(), d.extra["slot_status"].as_str(), d.extra["size"].as_str()), ("disk1", "HD-4000", "DISK_OK", "4000000000000"));
        assert_eq!(s.networks.iter().map(|n| (n.cidr.to_string(), n.vlan)).collect::<Vec<_>>(), [("10.77.20.0/24".into(), None), ("10.77.33.0/24".into(), Some(33))]);
        assert_eq!(s.complete.len(), 4);
        assert!(!format!("{:?}", s.records).contains("nicht-lesen"));
    }

    #[test]
    fn partial_answers_are_not_complete() {
        let mut p = parts();
        p.containers = Err(Diagnosis::Forbidden);
        p.disks = None;
        let s = snapshot(&p);
        assert!(!s.complete.contains("container") && !s.complete.contains("disk"));
        assert_eq!(s.gaps.len(), 1);
    }

    #[test]
    fn versions() {
        assert!(version("4.9.1") < (4, 25) && version("4.32.1+g1") > (4, 25) && version("") == (0, 0) && version("v10.1.84") == (10, 1));
    }
}
