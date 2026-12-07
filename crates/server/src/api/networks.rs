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

pub async fn detail(State(app): State<Shared>, Path(id): Path<Id>) -> ApiResult<Json<Value>> {
    let inv = app.store.inventory().await?;
    let n = inv.network(id).ok_or_else(ApiError::not_found)?;
    let cell = occupancy::cells(&inv, n);
    let members: Vec<Value> = inv
        .members(id)
        .into_iter()
        .map(|(e, i, a)| json!({
            "entity": entity_ref(&inv, e), "ip": a.ip, "cell": cell(a.ip), "state": a.state, "assignment": a.assignment, "scope": a.scope,
            "mac": i.mac, "medium": i.medium, "interface": i.name, "seen": a.last_seen,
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
