use crate::{error::ApiResult, Shared};
use axum::{
    extract::{Path, Query, State},
    Json,
};
use nodus_core::Id;
use serde::Deserialize;
use serde_json::{json, Value};

#[derive(Deserialize)]
pub struct From {
    from: Id,
}

/// Felder, bei denen vor dem Zusammenführen eine Wahl nötig ist.
pub async fn preview(State(app): State<Shared>, Path(id): Path<Id>, Query(q): Query<From>) -> ApiResult<Json<Value>> {
    Ok(Json(json!({"clashes": app.store.merge_preview(id, q.from).await?})))
}

#[derive(Deserialize)]
pub struct Merge {
    from: Id,
    #[serde(default)]
    take: Vec<String>,
}

pub async fn merge(State(app): State<Shared>, Path(id): Path<Id>, Json(b): Json<Merge>) -> ApiResult<Json<Value>> {
    Ok(Json(json!({"operation": app.store.merge(id, b.from, &b.take).await?})))
}

pub async fn split(State(app): State<Shared>, Path(id): Path<Id>) -> ApiResult<Json<Value>> {
    let (entity, op) = app.store.split(id).await?;
    Ok(Json(json!({"entity": entity, "operation": op})))
}

#[derive(Deserialize)]
pub struct Decide {
    join: bool,
}

pub async fn decide(State(app): State<Shared>, Path(id): Path<Id>, Json(b): Json<Decide>) -> ApiResult<Json<Value>> {
    Ok(Json(json!({"operation": app.store.decide(id, b.join).await?})))
}
