use super::overview::{entity_ref, module_on};
use crate::{error::ApiResult, Shared};
use axum::{
    extract::{Path, State},
    http::StatusCode,
    Json,
};
use nodus_core::{Id, Inventory};
use nodus_store::{BackupJob, BackupJobInput};
use serde_json::{json, Value};

pub fn view(inv: &Inventory, j: &BackupJob) -> Value {
    let mut v = json!(j);
    v["name"] = json!(j.name());
    v["failed"] = json!(j.failed());
    v["entities"] = json!(j.entities.iter().filter_map(|id| inv.entity(*id)).map(|e| entity_ref(inv, e)).collect::<Vec<_>>());
    v
}

pub async fn list(State(app): State<Shared>) -> ApiResult<Json<Value>> {
    let inv = app.store.inventory().await?;
    Ok(Json(json!(app.store.jobs().await?.iter().map(|j| view(&inv, j)).collect::<Vec<_>>())))
}

/// Für andere Seiten: nur wenn das Modul an ist.
pub async fn visible(app: &Shared) -> ApiResult<Vec<BackupJob>> {
    Ok(if module_on(app, "backup").await? { app.store.jobs().await? } else { vec![] })
}

pub async fn create(State(app): State<Shared>, Json(b): Json<BackupJobInput>) -> ApiResult<Json<Value>> {
    Ok(Json(json!({"id": app.store.save_job(None, b).await?})))
}

pub async fn update(State(app): State<Shared>, Path(id): Path<Id>, Json(b): Json<BackupJobInput>) -> ApiResult<StatusCode> {
    app.store.save_job(Some(id), b).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn remove(State(app): State<Shared>, Path(id): Path<Id>) -> ApiResult<StatusCode> {
    app.store.delete_job(id).await?;
    Ok(StatusCode::NO_CONTENT)
}
