use super::overview::entity_ref;
use crate::{
    error::{ApiError, ApiResult},
    Shared,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use nodus_core::{occupancy, Id};
use nodus_store::{NetworkInput, RangeInput};
use serde_json::{json, Value};

fn area_color(n: &nodus_core::Network, addr: std::net::IpAddr) -> Option<u8> {
    let o = nodus_core::ip::order(addr);
    // Reservierte Bereiche haben Vorrang vor DHCP, schmalere Bereiche vor breiteren.
    n.ranges
        .iter()
        .filter(|r| nodus_core::ip::order(r.from) <= o && o <= nodus_core::ip::order(r.to))
        .min_by_key(|r| (u8::from(r.kind != "reserved"), nodus_core::ip::order(r.to).1.saturating_sub(nodus_core::ip::order(r.from).1)))
        .map(|r| r.color.unwrap_or(0))
}

fn state_rank(state: &str) -> u8 {
    match state {
        nodus_core::state::OBSERVED => 2,
        nodus_core::state::CONFIGURED | nodus_core::state::DOCUMENTED => 1,
        _ => 0,
    }
}

fn is_generic_iface(name: Option<&str>) -> bool {
    match name.map(str::trim) {
        None | Some("") => true,
        Some(n) => matches!(n.to_ascii_lowercase().as_str(), "lan" | "wan" | "wifi" | "wlan" | "default"),
    }
}

fn source_rank(source: Option<&str>) -> u8 {
    match source {
        Some("unraid" | "docker") => 2,
        Some("unifi") => 1,
        _ => 0,
    }
}

fn member_priority(i: &nodus_core::Interface, a: &nodus_core::Address) -> (u8, bool, u8, i64, std::cmp::Reverse<i64>) {
    (
        state_rank(&a.state),
        !is_generic_iface(i.name.as_deref()),
        source_rank(a.source.as_deref()),
        a.last_seen.unwrap_or(0),
        std::cmp::Reverse(a.id),
    )
}

type CollapsedMember<'a> = (
    &'a nodus_core::Entity,
    &'a nodus_core::Interface,
    &'a nodus_core::Address,
    Vec<(&'a nodus_core::Interface, &'a nodus_core::Address)>,
);

/// Fasst mehrere automatisch erkannte Schnittstellen desselben Eintrags auf derselben Adresse zusammen
/// (z. B. Container-Schnittstelle `br0.x` und veralteter UniFi-`LAN`-Client mit zufälliger macvlan-MAC).
/// Manuell gepflegte Schnittstellen sowie Konflikte zwischen verschiedenen Einträgen bleiben getrennt.
fn collapse_members<'a>(
    raw: Vec<(&'a nodus_core::Entity, &'a nodus_core::Interface, &'a nodus_core::Address)>,
) -> Vec<CollapsedMember<'a>> {
    use std::collections::HashMap;
    let mut out: Vec<CollapsedMember<'a>> = Vec::with_capacity(raw.len());
    let mut seen: HashMap<(Id, std::net::IpAddr), usize> = HashMap::new();
    for (e, i, a) in raw {
        if i.origin != "sync" {
            out.push((e, i, a, Vec::new()));
            continue;
        }
        if let Some(&idx) = seen.get(&(e.id, a.ip)) {
            let entry = &mut out[idx];
            if member_priority(i, a) > member_priority(entry.1, entry.2) {
                let prev = (entry.1, entry.2);
                entry.1 = i;
                entry.2 = a;
                entry.3.push(prev);
            } else {
                entry.3.push((i, a));
            }
        } else {
            seen.insert((e.id, a.ip), out.len());
            out.push((e, i, a, Vec::new()));
        }
    }
    out
}

pub async fn assigned(State(app): State<Shared>) -> ApiResult<Json<Value>> {
    let inv = app.store.inventory().await?;
    let conflicts = inv.conflicts();
    let mut nets = inv.networks.clone();
    nets.sort_by_key(|n| (n.vlan.unwrap_or(i64::MAX), n.name.to_lowercase()));
    let summary: Vec<Value> = nets
        .iter()
        .map(|n| {
            let m = inv.members(n.id);
            let distinct: std::collections::HashSet<std::net::IpAddr> = m
                .iter()
                .filter(|(e, _, a)| e.archived_at.is_none() && a.state != nodus_core::state::HISTORICAL)
                .map(|(_, _, a)| a.ip)
                .collect();
            let live_count = distinct.len();
            let review = conflicts.iter().filter(|c| c.network == n.id).count();
            let free = if n.cidr.is_v4() {
                n.cidr.size().map(|s| {
                    let usable = if s <= 2 { s } else { s.saturating_sub(2) };
                    usable.saturating_sub(live_count as u64)
                })
            } else {
                None
            };
            let areas: Vec<Value> = n
                .ranges
                .iter()
                .map(|r| json!({"id": r.id, "type": r.kind, "label": r.label, "from": r.from, "to": r.to, "color": r.color}))
                .collect();
            json!({
                "id": n.id, "name": n.name, "vlan": n.vlan, "cidr": n.cidr, "gateway": n.gateway,
                "assigned": live_count, "free": free, "review": review, "areas": areas
            })
        })
        .collect();
    let mut items: Vec<Value> = Vec::new();
    for n in &nets {
        let cell = occupancy::cells(&inv, n);
        let live: Vec<_> = inv
            .members(n.id)
            .into_iter()
            .filter(|(e, _, a)| e.archived_at.is_none() && a.state != nodus_core::state::HISTORICAL)
            .collect();
        for (e, _i, a, alts) in collapse_members(live) {
            let c = cell(a.ip);
            let deviates = a.deviates || alts.iter().any(|(_, aa)| aa.deviates);
            items.push(json!({
                "address_id": a.id,
                "ip": a.ip,
                "network_id": n.id,
                "network_name": n.name,
                "vlan": n.vlan,
                "area_color": area_color(n, a.ip),
                "entity": entity_ref(&inv, e),
                "tags": e.tags,
                "hostname": e.hostname,
                "state": a.state,
                "cell": c,
                "source": a.source,
                "deviates": deviates,
            }));
        }
    }
    Ok(Json(json!({ "networks": summary, "items": items })))
}

pub async fn detail(State(app): State<Shared>, Path(id): Path<Id>) -> ApiResult<Json<Value>> {
    let inv = app.store.inventory().await?;
    let n = inv.network(id).ok_or_else(ApiError::not_found)?;
    let cell = occupancy::cells(&inv, n);
    let members: Vec<Value> = collapse_members(inv.members(id))
        .into_iter()
        .map(|(e, i, a, alts)| {
            let deviates = a.deviates || alts.iter().any(|(_, aa)| aa.deviates);
            let alt_macs: Vec<Value> = alts
                .iter()
                .map(|(ai, aa)| json!({ "mac": ai.mac, "interface": ai.name, "state": aa.state, "source": aa.source }))
                .collect();
            json!({
                "address_id": a.id,
                "entity": entity_ref(&inv, e), "ip": a.ip, "cell": cell(a.ip), "state": a.state, "assignment": a.assignment, "scope": a.scope,
                "mac": i.mac, "medium": i.medium, "interface": i.name, "seen": a.last_seen, "deviates": deviates,
                "hostname": e.hostname, "tags": e.tags, "source": a.source, "area_color": area_color(n, a.ip),
                "up": super::entities::uplink(&inv, e), "interfaces": e.interfaces.len(),
                "alt_macs": alt_macs,
            })
        })
        .collect();
    let conflicts: Vec<Value> = inv
        .conflicts()
        .iter()
        .filter(|c| c.network == id)
        .map(|c| json!({"ip": c.ip, "kind": c.kind, "error": c.is_error(), "entities": c.entities.iter().filter_map(|x| inv.entity(*x)).map(|x| entity_ref(&inv, x)).collect::<Vec<_>>()}))
        .collect();
    let nested: Vec<Value> = inv.networks.iter().filter(|o| o.id != id && o.domain == n.domain && o.cidr.overlaps(&n.cidr)).map(|o| json!({"id": o.id, "name": o.name, "cidr": o.cidr})).collect();
    let gateway = n.gateway.and_then(|g| inv.members(id).into_iter().find(|m| m.2.ip == g)).map(|m| entity_ref(&inv, m.0));
    Ok(Json(json!({
        "network": n, "cells": occupancy::map(&inv, n), "first": n.cidr.network(), "size": n.cidr.size(),
        "members": members, "conflicts": conflicts, "overlaps": nested, "gateway_entity": gateway,
    })))
}

pub async fn create(State(app): State<Shared>, Json(b): Json<NetworkInput>) -> ApiResult<(StatusCode, Json<Value>)> {
    Ok((StatusCode::CREATED, Json(json!({"id": app.store.save_network(None, b).await?}))))
}

pub async fn update(State(app): State<Shared>, Path(id): Path<Id>, Json(b): Json<NetworkInput>) -> ApiResult<StatusCode> {
    app.store.save_network(Some(id), b).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn remove(State(app): State<Shared>, Path(id): Path<Id>) -> ApiResult<StatusCode> {
    app.store.delete_network(id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn add_range(State(app): State<Shared>, Path(id): Path<Id>, Json(b): Json<RangeInput>) -> ApiResult<(StatusCode, Json<Value>)> {
    Ok((StatusCode::CREATED, Json(json!({"id": app.store.save_range(id, None, b).await?}))))
}

pub async fn update_range(State(app): State<Shared>, Path((id, range)): Path<(Id, Id)>, Json(b): Json<RangeInput>) -> ApiResult<StatusCode> {
    app.store.save_range(id, Some(range), b).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn remove_range(State(app): State<Shared>, Path((id, range)): Path<(Id, Id)>) -> ApiResult<StatusCode> {
    app.store.delete_range(id, range).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[cfg(test)]
mod tests {
    use super::collapse_members;
    use nodus_core::{Address, Entity, Interface};
    use std::net::IpAddr;

    fn addr(id: i64, ip: &str, state: &str, source: Option<&str>, seen: Option<i64>, deviates: bool) -> Address {
        Address {
            id,
            ip: ip.parse::<IpAddr>().unwrap(),
            network: Some(1),
            network_auto: true,
            scope: "lan".into(),
            assignment: "static".into(),
            state: state.into(),
            origin: "sync".into(),
            deviates,
            source: source.map(Into::into),
            first_seen: seen,
            last_seen: seen,
        }
    }

    fn iface(id: i64, name: &str, mac: &str, origin: &str, addresses: Vec<Address>) -> Interface {
        Interface {
            id,
            name: Some(name.into()),
            mac: Some(mac.into()),
            mac_class: Some("local"),
            medium: "lan".into(),
            uplink: None,
            uplink_detail: None,
            origin: origin.into(),
            reported: true,
            addresses,
        }
    }

    #[test]
    fn collapses_duplicate_sync_macs_on_same_entity_and_ip() {
        let mut e = Entity { id: 10, name: "Speicher".into(), kind: "container".into(), ..Default::default() };
        e.interfaces = vec![
            iface(1, "LAN", "02:00:5e:00:53:02", "sync", vec![addr(101, "10.77.30.4", "observed", Some("unifi"), Some(200), false)]),
            iface(2, "br0.30", "02:00:5e:00:53:01", "sync", vec![addr(102, "10.77.30.4", "observed", Some("unraid"), Some(150), false)]),
        ];
        let raw = vec![(&e, &e.interfaces[0], &e.interfaces[0].addresses[0]), (&e, &e.interfaces[1], &e.interfaces[1].addresses[0])];
        let out = collapse_members(raw);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].1.name.as_deref(), Some("br0.30"));
        assert_eq!(out[0].1.mac.as_deref(), Some("02:00:5e:00:53:01"));
        assert_eq!(out[0].3.len(), 1);
        assert_eq!(out[0].3[0].0.mac.as_deref(), Some("02:00:5e:00:53:02"));
    }

    #[test]
    fn keeps_different_entities_different_ips_and_manual_rows() {
        let mut a = Entity { id: 1, name: "Alpha".into(), ..Default::default() };
        a.interfaces = vec![
            iface(1, "eth0", "00:00:5e:00:53:11", "sync", vec![addr(1, "10.77.30.10", "observed", Some("unifi"), Some(100), false)]),
            iface(2, "wlan0", "00:00:5e:00:53:12", "sync", vec![addr(2, "10.77.30.11", "observed", Some("unifi"), Some(100), false)]),
            iface(3, "doku", "00:00:5e:00:53:13", "manual", vec![addr(3, "10.77.30.10", "documented", Some("manual"), None, false)]),
        ];
        let mut b = Entity { id: 2, name: "Beta".into(), ..Default::default() };
        b.interfaces = vec![iface(4, "LAN", "00:00:5e:00:53:21", "sync", vec![addr(4, "10.77.30.10", "observed", Some("unifi"), Some(100), false)])];
        let raw = vec![
            (&a, &a.interfaces[0], &a.interfaces[0].addresses[0]),
            (&a, &a.interfaces[1], &a.interfaces[1].addresses[0]),
            (&a, &a.interfaces[2], &a.interfaces[2].addresses[0]),
            (&b, &b.interfaces[0], &b.interfaces[0].addresses[0]),
        ];
        assert_eq!(collapse_members(raw).len(), 4);
    }

    #[test]
    fn prefers_observed_over_historical_even_if_generic_iface() {
        let mut e = Entity { id: 3, name: "Sonde".into(), kind: "container".into(), ..Default::default() };
        e.interfaces = vec![
            iface(1, "br0.30", "02:00:5e:00:53:31", "sync", vec![addr(1, "10.77.30.6", "historical", Some("unraid"), Some(50), true)]),
            iface(2, "LAN", "02:00:5e:00:53:32", "sync", vec![addr(2, "10.77.30.6", "observed", Some("unifi"), Some(300), false)]),
        ];
        let raw = vec![(&e, &e.interfaces[0], &e.interfaces[0].addresses[0]), (&e, &e.interfaces[1], &e.interfaces[1].addresses[0])];
        let out = collapse_members(raw);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].1.mac.as_deref(), Some("02:00:5e:00:53:32"));
        assert!(out[0].3[0].1.deviates);
    }
}
