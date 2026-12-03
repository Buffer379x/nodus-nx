//! Topologie und Seiten.
use super::overview::{entity_ref, module_on};
use crate::{
    error::{ApiError, ApiResult},
    Shared,
};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use nodus_core::{topology, Inventory};
use nodus_store::{Page, PageInput};
use serde_json::{json, Value};

pub async fn topology(State(app): State<Shared>) -> ApiResult<Json<Value>> {
    let inv = app.store.inventory().await?;
    let l: Vec<Value> = topology::links(&inv).iter().filter_map(|l| Some(json!({"entity": entity_ref(&inv, inv.entity(l.id)?), "parent": l.parent, "medium": l.medium, "detail": l.detail}))).collect();
    Ok(Json(json!(l)))
}

/// Für andere Bereiche: nur wenn das Modul an ist.
pub async fn visible_pages(app: &Shared) -> ApiResult<Vec<Page>> {
    Ok(if module_on(app, "pages").await? { app.store.pages().await? } else { vec![] })
}

fn head(inv: &Inventory, p: &Page) -> Value {
    json!({"id": p.id, "title": p.title, "created_at": p.created_at, "updated_at": p.updated_at, "entities": p.entities().iter().filter_map(|id| inv.entity(*id)).map(|e| entity_ref(inv, e)).collect::<Vec<_>>()})
}

pub async fn pages(State(app): State<Shared>) -> ApiResult<Json<Value>> {
    let inv = app.store.inventory().await?;
    Ok(Json(json!(app.store.pages().await?.iter().map(|p| head(&inv, p)).collect::<Vec<_>>())))
}

pub async fn page(State(app): State<Shared>, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    let inv = app.store.inventory().await?;
    let p = app.store.pages().await?.into_iter().find(|p| p.id == id).ok_or_else(ApiError::not_found)?;
    let mut v = head(&inv, &p);
    v["body"] = json!(p.body);
    Ok(Json(v))
}

pub async fn add_page(State(app): State<Shared>, Json(b): Json<PageInput>) -> ApiResult<Json<Value>> {
    Ok(Json(json!(app.store.add_page(b).await?)))
}

pub async fn save_page(State(app): State<Shared>, Path(id): Path<i64>, Json(b): Json<PageInput>) -> ApiResult<Json<Value>> {
    let p = app.store.save_page(id, b).await?;
    Ok(Json(json!(p.ok_or_else(|| ApiError::new(StatusCode::CONFLICT, "changed", "Die Seite wurde inzwischen woanders geändert. Kopiere deinen Text und lade sie neu."))?)))
}

pub async fn remove_page(State(app): State<Shared>, Path(id): Path<i64>) -> ApiResult<StatusCode> {
    app.store.delete_page(id).await?;
    Ok(StatusCode::NO_CONTENT)
}
