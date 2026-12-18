use crate::{
    error::{ApiError, ApiResult},
    sync, Shared,
};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use nodus_adapters::{needs_secret, BaseUrl, ADAPTERS};
use nodus_store::IntegrationInput;
use serde::Deserialize;
use serde_json::{json, Value};

pub async fn list(State(app): State<Shared>) -> ApiResult<Json<Value>> {
    let locked = app.store.locked(&app.vault).await?;
    let l = app.store.integrations().await?;
    let items: Vec<Value> = l
        .iter()
        .map(|i| {
            let mut v = json!(i);
            v["running"] = json!(app.running.active(i.id));
            v["locked"] = json!(locked.contains(&i.name));
            v
        })
        .collect();
    let kinds: Vec<Value> = ADAPTERS.iter().map(|k| json!({"id": k.0, "name": k.1, "secret": needs_secret(k.0)})).collect();
    Ok(Json(json!({"items": items, "kinds": kinds})))
}

/// Nur bekannte Felder mit passendem Typ.
fn prepare(mut x: IntegrationInput) -> ApiResult<IntegrationInput> {
    if !ADAPTERS.iter().any(|k| k.0 == x.kind) {
        return Err(ApiError::invalid("kind", "Diese Art von System wird nicht unterstützt."));
    }
    x.base_url = BaseUrl::parse(&x.base_url).map_err(|d| ApiError::invalid("base_url", d.text()))?.to_string();
    x.secret = x.secret.trim().into();
    let o = match x.options {
        Value::Null => Default::default(),
        Value::Object(o) => o,
        _ => return Err(ApiError::invalid("options", "Unbekannte Angabe.")),
    };
    let ok = o.iter().all(|(k, v)| match k.as_str() {
        "archive" | "disks" => v.is_boolean(),
        "host" => v.as_i64().is_some_and(|n| n > 0),
        "site" => v.as_str().is_some_and(|s| s.len() <= 64 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')),
        _ => false,
    });
    if !ok {
        return Err(ApiError::invalid("options", "Unbekannte Angabe."));
    }
    x.options = Value::Object(o);
    Ok(x)
}

pub async fn create(State(app): State<Shared>, Json(b): Json<IntegrationInput>) -> ApiResult<Json<Value>> {
    let b = prepare(b)?;
    if b.secret.is_empty() && needs_secret(&b.kind) {
        return Err(ApiError::invalid("secret", "Bitte den Zugang eintragen."));
    }
    let jobs = b.kind == "duplicati";
    let id = app.store.save_integration(&app.vault, None, b).await?;
    if jobs {
        // Wer Duplicati anbindet, will die Jobs auch sehen.
        app.store.set_module("backup", true).await?;
    }
    Ok(Json(json!({"id": id})))
}

pub async fn update(State(app): State<Shared>, Path(id): Path<i64>, Json(b): Json<IntegrationInput>) -> ApiResult<StatusCode> {
    app.store.save_integration(&app.vault, Some(id), prepare(b)?).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Remove {
    #[serde(default)]
    discard: bool,
}

pub async fn remove(State(app): State<Shared>, Path(id): Path<i64>, Query(q): Query<Remove>) -> ApiResult<StatusCode> {
    app.store.delete_integration(id, !q.discard).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn check(State(app): State<Shared>, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    Ok(Json(json!(sync::check(&app, id).await?)))
}

#[derive(Deserialize)]
pub struct Pin {
    pin: Option<String>,
}

pub async fn pin(State(app): State<Shared>, Path(id): Path<i64>, Json(b): Json<Pin>) -> ApiResult<StatusCode> {
    app.store.set_pin(&app.vault, id, b.pin.as_deref()).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn run(State(app): State<Shared>, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    let i = app.store.integration(id).await?;
    if i.kind == "duplicati" && !super::overview::module_on(&app, "backup").await? {
        return Err(ApiError::new(StatusCode::CONFLICT, "module", "Das Modul Backup-Jobs ist ausgeschaltet."));
    }
    if !i.passed {
        return Err(ApiError::new(StatusCode::CONFLICT, "unchecked", "Zuerst muss die Prüfung bestanden sein."));
    }
    let a = app.clone();
    // Läuft weiter, auch wenn der Browser geschlossen wird.
    let ran = tokio::spawn(async move { sync::once(&a, id, "manual").await }).await.unwrap_or(false);
    if !ran {
        return Err(ApiError::new(StatusCode::CONFLICT, "running", "Es läuft gerade ein Abgleich."));
    }
    Ok(Json(json!(app.store.runs(id).await?.into_iter().next())))
}

pub async fn read_disks(State(app): State<Shared>, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    let i = app.store.integration(id).await?;
    if i.kind != "unraid" {
        return Err(ApiError::new(StatusCode::CONFLICT, "unsupported", "Nur Unraid-Anbindungen liefern Datenträger."));
    }
    if !super::overview::module_on(&app, "disks").await? {
        return Err(ApiError::new(StatusCode::CONFLICT, "module", "Das Modul Datenträger ist ausgeschaltet."));
    }
    if !i.passed {
        return Err(ApiError::new(StatusCode::CONFLICT, "unchecked", "Zuerst muss die Prüfung bestanden sein."));
    }
    let a = app.clone();
    let ran = tokio::spawn(async move { sync::disks(&a, id).await }).await.unwrap_or(false);
    if !ran {
        return Err(ApiError::new(StatusCode::CONFLICT, "running", "Es läuft gerade ein Abgleich."));
    }
    Ok(Json(json!(app.store.runs(id).await?.into_iter().next())))
}

pub async fn runs(State(app): State<Shared>, Path(id): Path<i64>) -> ApiResult<Json<Value>> {
    app.store.integration(id).await?;
    Ok(Json(json!(app.store.runs(id).await?)))
}
