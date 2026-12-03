//! Docker Engine über einen Socket-Proxy, der nur Leserechte gibt. Felder: docs/API_CAPABILITIES.md.
use crate::{
    client::{arr, text, Shared},
    unraid::{connection, container_interfaces, port_text, version, webui, Ctx, Port},
    Client, Diagnosis, Report, Rule, State, Target,
};
use nodus_core::{ip, Cidr, ObsNetwork, Record, Snapshot};
use serde_json::Value;
use std::{collections::{HashMap, HashSet}, sync::Arc};

pub const RULES: &[Rule] = &[("GET", "/info"), ("GET", "/containers/json"), ("GET", "/networks")];

pub fn client(t: Target) -> Shared {
    Arc::new(Client::new(t, RULES, vec![]))
}

struct Parts {
    info: Result<Value, Diagnosis>,
    containers: Value,
    networks: Result<Value, Diagnosis>,
}

/// Der Proxy sperrt einzelne Bereiche mit 403. Das beendet nicht den ganzen Lauf.
fn soft(r: Result<Value, Diagnosis>) -> Result<Result<Value, Diagnosis>, Diagnosis> {
    match r {
        Err(e @ (Diagnosis::Forbidden | Diagnosis::NotFound | Diagnosis::Format(_))) => Ok(Err(e)),
        Err(e) => Err(e),
        Ok(v) => Ok(Ok(v)),
    }
}

async fn read(c: &Client) -> Result<Parts, Diagnosis> {
    let list = |v: Value| if v.is_array() { Ok(v) } else { Err(Diagnosis::Format("keine Liste".into())) };
    let containers = list(c.json("GET", "/containers/json", &[("all", "true")], None).await?)?;
    let networks = soft(c.json("GET", "/networks", &[], None).await.and_then(list))?;
    let info = soft(c.json("GET", "/info", &[], None).await)?;
    Ok(Parts { info, containers, networks })
}

pub async fn fetch(c: &Client) -> Result<Snapshot, Diagnosis> {
    Ok(snapshot(&read(c).await?))
}

fn snapshot(p: &Parts) -> Snapshot {
    let mut s = Snapshot::default();
    let mut h = Record::new("host", "host");
    if let Ok(i) = &p.info {
        h.set("name", text(i, "Name")).set("hostname", text(i, "Name")).set("os", text(i, "OperatingSystem")).note("docker", text(i, "ServerVersion"));
        s.complete.insert("host");
    } else {
        h.set("name", "Docker");
        s.gaps.push("Angaben zum Host sind nicht freigegeben.".into());
    }
    h.set("kind", "server");
    s.records.push(h);
    let mut drivers = HashMap::new();
    match &p.networks {
        Ok(v) => {
            for n in v.as_array().into_iter().flatten() {
                drivers.insert(text(n, "Name").to_string(), text(n, "Driver").to_string());
                if matches!(text(n, "Driver"), "macvlan" | "ipvlan") {
                    s.networks.extend(network(n));
                }
            }
        }
        Err(e) => s.gaps.push(format!("Docker-Netze: {}", e.text())),
    }
    s.records.extend(containers(&p.containers, &drivers));
    s.complete.insert("container");
    s
}

fn network(n: &Value) -> Vec<ObsNetwork> {
    let vlan = text(&n["Options"], "parent").rsplit_once('.').and_then(|(_, v)| v.parse().ok()).filter(|v| (1..=4094).contains(v));
    arr(&n["IPAM"], "Config")
        .iter()
        .filter_map(|c| {
            let cidr: Cidr = text(c, "Subnet").parse().ok()?;
            let gateway = ip::parse_ip(text(c, "Gateway")).ok().filter(|g| cidr.contains(*g));
            Some(ObsNetwork { name: format!("Docker {}", text(n, "Name")), cidr, vlan, gateway, dhcp: None })
        })
        .collect()
}

fn containers(v: &Value, drivers: &HashMap<String, String>) -> Vec<Record> {
    let list = v.as_array().map_or(&[][..], Vec::as_slice);
    // Verknüpfte Container tragen Namen wie /anderer/alias, der eigene hat nur einen Schrägstrich.
    let name_of = |c: &Value| {
        let l = arr(c, "Names");
        l.iter().filter_map(Value::as_str).map(|n| n.trim_start_matches('/')).find(|n| !n.contains('/')).unwrap_or_default().to_string()
    };
    let by_id: HashMap<&str, &Value> = list.iter().map(|x| (text(x, "Id"), x)).collect();
    let (mut out, mut seen): (Vec<Record>, _) = (vec![], HashSet::new());
    for c in list {
        let name = name_of(c);
        if name.is_empty() || !seen.insert(name.clone()) {
            continue;
        }
        let running = matches!(text(c, "State"), "running" | "restarting" | "paused");
        let mode = text(&c["HostConfig"], "NetworkMode");
        let ports: Vec<Port> = arr(c, "Ports").iter().filter_map(|p| Some(Port { public: p["PublicPort"].as_u64(), private: p["PrivatePort"].as_u64()?, proto: text(p, "Type").into() })).collect();
        let mut r = Record::new("container", &name);
        r.host = Some("host".into());
        r.state = if running { "online" } else { "stopped" }.into();
        r.interfaces = container_interfaces(&c["NetworkSettings"], mode, running, &Ctx { drivers, host_ip: None });
        let shown = match mode.strip_prefix("container:") {
            Some(id) => by_id.get(id).map_or_else(|| "container".into(), |x| format!("container:{}", name_of(x))),
            None => mode.to_string(),
        };
        r.set("name", &name).set("kind", "container").set("image", text(c, "Image")).set("netmode", shown).set("ports", port_text(&ports));
        let bridge = mode != "host" && !matches!(drivers.get(mode).map(String::as_str), Some("macvlan" | "ipvlan"));
        if let Some(u) = c.pointer("/Labels/net.unraid.docker.webui").and_then(Value::as_str).and_then(|t| webui(t, r.lan_ips().next(), None, &ports, bridge)) {
            r.set("url", u);
        }
        if let Some(p) = c.pointer("/Labels/com.docker.compose.project").and_then(Value::as_str) {
            r.note("project", p);
        }
        out.push(r);
    }
    out
}

pub async fn check(c: &Client) -> Report {
    let mut r = Report::default();
    let p = match read(c).await {
        Ok(p) => p,
        Err(e) => {
            r.fail(&e);
            return r.finish();
        }
    };
    connection(&mut r, &c.target().base, c.target().pin.is_some());
    match &p.info {
        Ok(i) => {
            let v = text(i, "ServerVersion");
            r.version = Some(format!("Docker {v}"));
            r.add("version", "Version", if version(v) < (20, 10) { State::Warn } else { State::Ok }, format!("Docker {v}"));
        }
        Err(e) => r.add("version", "Angaben zum Host", State::Info, format!("Nicht freigegeben (INFO=1 am Proxy), der Host heißt dann „Docker“. {}", e.text())),
    }
    let l = p.containers.as_array().map_or(0, Vec::len);
    let running = p.containers.as_array().into_iter().flatten().filter(|c| text(c, "State") == "running").count();
    r.add("containers", "Container", State::Ok, format!("{l} gemeldet, davon laufen {running}"));
    match &p.networks {
        Ok(v) => {
            let mut n: HashMap<&str, usize> = HashMap::new();
            for x in v.as_array().into_iter().flatten() {
                *n.entry(text(x, "Driver")).or_default() += 1;
            }
            let mut t: Vec<String> = n.iter().map(|(k, c)| format!("{k} {c}")).collect();
            t.sort();
            r.add("networks", "Docker-Netze", State::Ok, t.join(", "));
        }
        Err(e) => r.add("networks", "Docker-Netze", State::Warn, format!("Nicht freigegeben (NETWORKS=1 am Proxy). Ohne sie ist unklar, welche Adressen im LAN liegen. {}", e.text())),
    }
    r.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn parts() -> Parts {
        Parts {
            info: Ok(json!({"Name": "fels", "OperatingSystem": "Beispiel OS 1", "ServerVersion": "29.0.1"})),
            networks: Ok(json!([{"Name": "bridge", "Driver": "bridge", "IPAM": {"Config": [{"Subnet": "172.17.0.0/16"}]}}, {"Name": "lan33", "Driver": "macvlan", "Options": {"parent": "eth0.33"}, "IPAM": {"Config": [{"Subnet": "10.77.33.0/24", "Gateway": "10.77.33.1"}]}}])),
            containers: json!([
                {"Id": "aa", "Names": ["/proxy/db", "/datenbank"], "Image": "bild/db:1", "State": "running", "Ports": [{"PrivatePort": 5432, "Type": "tcp"}], "Labels": {"com.docker.compose.project": "laden", "geheim": "nicht-lesen"}, "HostConfig": {"NetworkMode": "bridge"}, "NetworkSettings": {"Networks": {"bridge": {"IPAMConfig": null, "IPAddress": "172.17.0.3", "MacAddress": "02:42:ac:11:00:03"}}}},
                {"Id": "bb", "Names": ["/kamera"], "Image": "bild/kamera", "State": "exited", "Ports": [], "Labels": null, "HostConfig": {"NetworkMode": "lan33"}, "NetworkSettings": {"Networks": {"lan33": {"IPAMConfig": {"IPv4Address": "10.77.33.9"}, "IPAddress": ""}}}},
                {"Id": "cc", "Names": ["/neben"], "Image": "bild/neben", "State": "running", "Ports": [{"IP": "0.0.0.0", "PrivatePort": 80, "PublicPort": 8080, "Type": "tcp"}, {"IP": "::", "PrivatePort": 80, "PublicPort": 8080, "Type": "tcp"}], "HostConfig": {"NetworkMode": "container:aa"}, "NetworkSettings": {"Networks": {}}}]),
        }
    }

    #[test]
    fn normalizes() {
        let s = snapshot(&parts());
        let get = |k: &str| s.records.iter().find(|r| r.key == k).unwrap();
        assert_eq!((get("host").fields["name"].as_str(), get("host").fields["os"].as_str()), ("fels", "Beispiel OS 1"));
        let d = get("datenbank");
        assert_eq!((d.state.as_str(), d.extra["project"].as_str(), d.interfaces[0].addresses[0].scope.as_str()), ("online", "laden", "docker_internal"));
        assert!(!serde_json::to_string(&s.records).unwrap().contains("nicht-lesen"));
        let k = get("kamera");
        assert_eq!((k.state.as_str(), k.interfaces[0].addresses[0].ip.as_str(), k.interfaces[0].addresses[0].observed), ("stopped", "10.77.33.9", false));
        let n = get("neben");
        assert_eq!((n.fields["netmode"].as_str(), n.fields["ports"].as_str(), n.interfaces.len()), ("container:datenbank", "8080:80", 0));
        assert_eq!(s.networks.iter().map(|n| (n.name.as_str(), n.vlan)).collect::<Vec<_>>(), [("Docker lan33", Some(33))]);
        assert!(s.complete.contains("container") && s.gaps.is_empty());
    }

    #[test]
    fn closed_areas_are_named() {
        let s = snapshot(&Parts { info: Err(Diagnosis::Forbidden), networks: Err(Diagnosis::Forbidden), ..parts() });
        assert!(s.complete.contains("container") && !s.complete.contains("host") && s.gaps.len() == 2);
        assert!(RULES.iter().all(|r| r.0 == "GET"));
    }
}
