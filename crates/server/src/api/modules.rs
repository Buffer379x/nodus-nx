//! Seiten und SMART-Tests.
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
use nodus_core::Inventory;
use nodus_store::{Page, PageInput, SmartTestInput};
use serde::Deserialize;
use serde_json::{json, Value};

/// Für die Navigation: Anzahl aktiver SMART-Tests (nur wenn das Datenträger-Modul an ist).
pub async fn smart_test_count(app: &Shared) -> ApiResult<usize> {
    if !module_on(app, "disks").await? {
        return Ok(0);
    }
    Ok(app.store.smart_tests().await?.iter().filter(|t| t.archived_at.is_none()).count())
}

pub async fn smart_tests(State(app): State<Shared>) -> ApiResult<Json<Value>> {
    if !module_on(&app, "disks").await? {
        return Err(ApiError::not_found());
    }
    Ok(Json(json!(app.store.smart_tests().await?)))
}

pub async fn add_smart_test(State(app): State<Shared>, Json(b): Json<SmartTestInput>) -> ApiResult<Json<Value>> {
    if !module_on(&app, "disks").await? {
        return Err(ApiError::not_found());
    }
    let id = app.store.create_smart_test(b).await?;
    Ok(Json(json!({ "id": id })))
}

pub async fn save_smart_test(State(app): State<Shared>, Path(id): Path<i64>, Json(b): Json<SmartTestInput>) -> ApiResult<StatusCode> {
    if !module_on(&app, "disks").await? {
        return Err(ApiError::not_found());
    }
    app.store.update_smart_test(id, b).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct ArchiveBody {
    archived: bool,
}

pub async fn archive_smart_test(State(app): State<Shared>, Path(id): Path<i64>, Json(b): Json<ArchiveBody>) -> ApiResult<StatusCode> {
    if !module_on(&app, "disks").await? {
        return Err(ApiError::not_found());
    }
    app.store.archive_smart_test(id, b.archived).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn remove_smart_test(State(app): State<Shared>, Path(id): Path<i64>) -> ApiResult<StatusCode> {
    if !module_on(&app, "disks").await? {
        return Err(ApiError::not_found());
    }
    app.store.delete_smart_test(id).await?;
    Ok(StatusCode::NO_CONTENT)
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
