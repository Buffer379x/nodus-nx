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
        .and_then(|r| r.color)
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
        for (e, _i, a) in inv.members(n.id) {
            if e.archived_at.is_some() || a.state == nodus_core::state::HISTORICAL {
                continue;
            }
            let c = cell(a.ip);
            items.push(json!({
                "address_id": a.id,
                "ip": a.ip,
                "network_id": n.id,
                "network_name": n.name,
                "vlan": n.vlan,
                "area_color": area_color(n, a.ip),
                "entity": entity_ref(&inv, e),
                "hostname": e.hostname,
                "state": a.state,
                "cell": c,
                "source": a.source,
                "deviates": a.deviates,
            }));
        }
    }
    Ok(Json(json!({ "networks": summary, "items": items })))
}

pub async fn detail(State(app): State<Shared>, Path(id): Path<Id>) -> ApiResult<Json<Value>> {
    let inv = app.store.inventory().await?;
    let n = inv.network(id).ok_or_else(ApiError::not_found)?;
    let cell = occupancy::cells(&inv, n);
    let members: Vec<Value> = inv
        .members(id)
        .into_iter()
        .map(|(e, i, a)| json!({
            "address_id": a.id,
            "entity": entity_ref(&inv, e), "ip": a.ip, "cell": cell(a.ip), "state": a.state, "assignment": a.assignment, "scope": a.scope,
            "mac": i.mac, "medium": i.medium, "interface": i.name, "seen": a.last_seen, "deviates": a.deviates,
            "hostname": e.hostname, "source": a.source, "area_color": area_color(n, a.ip),
            "up": super::entities::uplink(&inv, e), "interfaces": e.interfaces.len(),
        }))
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
