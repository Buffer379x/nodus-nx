use super::overview::{module_available, module_exists};
use crate::{
    error::{ApiError, ApiResult},
    Shared,
};
use axum::{
    body::Body,
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use futures_util::StreamExt;
use nodus_core::Id;
use nodus_store::{CustomFieldInput, ViewInput};
use serde::Deserialize;
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use tokio::{io::{AsyncReadExt, AsyncWriteExt}, time::timeout_at};

const MAX_UPLOAD: u64 = 2 * 1024 * 1024 * 1024;
const MAX_UPLOAD_TIME: Duration = Duration::from_secs(15 * 60);
/// Längste Pause zwischen zwei Teilen einer Übertragung.
const MAX_PAUSE: Duration = Duration::from_secs(20);

/// Erlaubte Einstellungen mit ihren Feldern und Typen.
fn setting_ok(key: &str, v: &Value) -> bool {
    let Some(o) = v.as_object() else { return false };
    let ident = |v: &Value| v.as_str().is_some_and(|s| !s.is_empty() && s.len() <= 40 && s.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'));
    let int = |v: &Value, a: i64, b: i64| v.as_i64().is_some_and(|n| (a..=b).contains(&n));
    o.iter().all(|(k, v)| match (key, k.as_str()) {
        ("appearance", "theme" | "scheme" | "row") => ident(v),
        ("appearance", "map_pos") => matches!(v.as_str(), Some("left" | "right")),
        ("appearance", "hints" | "map_open") => v.is_boolean(),
        ("general", "start") => ident(v),
        ("report", _) => ident(&json!(k)) && v.is_boolean(),
        ("backup", "daily") => v.is_boolean(),
        ("backup", "keep") => int(v, 1, 365),
        ("backup", "history_days") => int(v, 7, 3650),
        ("disks", "age_yellow" | "age_red") => int(v, 1, 50),
        _ => false,
    }) && o.len() <= 30
}

pub async fn set_setting(State(app): State<Shared>, Path(key): Path<String>, Json(v): Json<Value>) -> ApiResult<StatusCode> {
    if !setting_ok(&key, &v) {
        return Err(ApiError::invalid("value", "Diese Einstellung ist ungültig."));
    }
    if key == "disks" {
        let y = v.get("age_yellow").and_then(Value::as_i64).unwrap_or(3);
        let r = v.get("age_red").and_then(Value::as_i64).unwrap_or(5);
        if r <= y {
            return Err(ApiError::invalid("age_red", "Rot ab muss größer als Gelb ab sein."));
        }
    }
    app.store.set_setting(&key, &v).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Switch {
    enabled: bool,
}

pub async fn set_module(State(app): State<Shared>, Path(id): Path<String>, Json(b): Json<Switch>) -> ApiResult<StatusCode> {
    if !module_exists(&id) {
        return Err(ApiError::not_found());
    }
    if b.enabled && !module_available(&id) {
        return Err(ApiError::invalid("enabled", "Dieses Modul ist in dieser Version noch nicht enthalten."));
    }
    app.store.set_module(&id, b.enabled).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn add_view(State(app): State<Shared>, Json(b): Json<ViewInput>) -> ApiResult<Json<Value>> {
    Ok(Json(json!({"id": app.store.save_view(None, b).await?})))
}

pub async fn update_view(State(app): State<Shared>, Path(id): Path<Id>, Json(b): Json<ViewInput>) -> ApiResult<StatusCode> {
    app.store.save_view(Some(id), b).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn order_views(State(app): State<Shared>, Json(ids): Json<Vec<Id>>) -> ApiResult<StatusCode> {
    app.store.order_views(&ids).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn remove_view(State(app): State<Shared>, Path(id): Path<Id>) -> ApiResult<StatusCode> {
    app.store.delete_view(id).await?;
    Ok(StatusCode::NO_CONTENT)
}

#[derive(Deserialize)]
pub struct Name {
    name: String,
    #[serde(default)]
    color: Option<Value>,
}

fn parse_color(v: Option<&Value>) -> ApiResult<Option<Option<u8>>> {
    match v {
        None => Ok(None),
        Some(Value::Null) => Ok(Some(None)),
        Some(Value::Number(n)) => n
            .as_u64()
            .and_then(|x| u8::try_from(x).ok())
            .filter(|x| *x <= 8)
            .map(|x| Some(Some(x)))
            .ok_or_else(|| ApiError::invalid("color", "Bitte eine der neun vorgegebenen Farben wählen.")),
        _ => Err(ApiError::invalid("color", "Bitte eine der neun vorgegebenen Farben wählen.")),
    }
}

fn is_tag(kind: &str) -> ApiResult<bool> {
    match kind {
        "tags" => Ok(true),
        "categories" => Ok(false),
        _ => Err(ApiError::not_found()),
    }
}

pub async fn add_label(State(app): State<Shared>, Path(kind): Path<String>, Json(b): Json<Name>) -> ApiResult<Json<Value>> {
    let tag = is_tag(&kind)?;
    let id = if tag {
        let color = parse_color(b.color.as_ref())?.flatten();
        app.store.create_tag(&b.name, color).await?
    } else {
        app.store.add_label(false, &b.name).await?
    };
    Ok(Json(json!({"id": id})))
}

pub async fn rename_label(State(app): State<Shared>, Path((kind, id)): Path<(String, Id)>, Json(b): Json<Name>) -> ApiResult<StatusCode> {
    let tag = is_tag(&kind)?;
    if tag {
        let color = parse_color(b.color.as_ref())?;
        app.store.update_tag(id, &b.name, color).await?;
    } else {
        app.store.rename_label(false, id, &b.name).await?;
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn remove_label(State(app): State<Shared>, Path((kind, id)): Path<(String, Id)>) -> ApiResult<StatusCode> {
    app.store.delete_label(is_tag(&kind)?, id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn add_field(State(app): State<Shared>, Json(b): Json<CustomFieldInput>) -> ApiResult<Json<Value>> {
    Ok(Json(json!({"id": app.store.save_field(None, b).await?})))
}

pub async fn update_field(State(app): State<Shared>, Path(id): Path<Id>, Json(b): Json<CustomFieldInput>) -> ApiResult<StatusCode> {
    app.store.save_field(Some(id), b).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn remove_field(State(app): State<Shared>, Path(id): Path<Id>) -> ApiResult<StatusCode> {
    app.store.delete_field(id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn backups(State(app): State<Shared>) -> ApiResult<Json<Value>> {
    Ok(Json(json!(app.store.backups().await?)))
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Backup {
    /// Gesetzt: Zugangsdaten kommen mit diesem Passwort verschlüsselt hinein.
    password: Option<String>,
}

pub async fn backup(State(app): State<Shared>, Json(b): Json<Backup>) -> ApiResult<Json<Value>> {
    let name = match b.password {
        Some(p) => app.store.backup_sealed(&app.vault, &p).await?,
        None => app.store.backup("manual").await?,
    };
    Ok(Json(json!({"name": name})))
}

pub async fn download(State(app): State<Shared>, Path(name): Path<String>) -> ApiResult<Response> {
    let p = app.store.backup_path(&name)?;
    let f = tokio::fs::File::open(&p).await.map_err(nodus_store::Error::from)?;
    let size = f.metadata().await.map_err(nodus_store::Error::from)?.len();
    let parts = futures_util::stream::try_unfold(f, |mut f| async move {
        let mut b = vec![0; 64 * 1024];
        let n = f.read(&mut b).await?;
        b.truncate(n);
        Ok::<_, std::io::Error>((n > 0).then_some((b, f)))
    });
    let head = [
        (header::CONTENT_TYPE, "application/octet-stream".to_string()),
        (header::CONTENT_LENGTH, size.to_string()),
        (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{name}\"")),
    ];
    Ok((head, Body::from_stream(parts)).into_response())
}

pub async fn remove_backup(State(app): State<Shared>, Path(name): Path<String>) -> ApiResult<StatusCode> {
    app.store.delete_backup(&name).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Passwort einer Sicherung, prozentkodiert in einer Kopfzeile.
fn unlock(h: &HeaderMap) -> Option<String> {
    let v = h.get("x-nodus-unlock")?.to_str().ok()?.as_bytes();
    let mut out = vec![];
    let mut i = 0;
    while i < v.len() {
        match v[i] {
            b'%' => {
                out.push(u8::from_str_radix(std::str::from_utf8(v.get(i + 1..i + 3)?).ok()?, 16).ok()?);
                i += 3;
            }
            c => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8(out).ok()
}

pub async fn restore(State(app): State<Shared>, Path(name): Path<String>, h: HeaderMap) -> ApiResult<StatusCode> {
    let p = app.store.backup_path(&name)?;
    app.store.restore(&p, unlock(&h).as_deref().map(|w| (&app.vault, w)), false).await?;
    tracing::info!(file = %name, "Sicherung wiederhergestellt");
    Ok(StatusCode::NO_CONTENT)
}

pub async fn restore_upload(State(app): State<Shared>, h: HeaderMap, body: Body) -> ApiResult<StatusCode> {
    restore_body(&app, &h, body, false).await
}

/// `first`: vor der Einrichtung. Gibt es am Ende doch ein Konto, wird nichts ersetzt.
pub async fn restore_body(app: &Shared, h: &HeaderMap, body: Body, first: bool) -> ApiResult<StatusCode> {
    let p = app.store.upload_path(&crate::auth::hex(&crate::auth::random::<16>()?));
    let until = Instant::now() + MAX_UPLOAD_TIME;
    let late = |_| ApiError::new(StatusCode::REQUEST_TIMEOUT, "upload", "Die Übertragung dauert zu lange.");
    let r = async {
        let mut f = tokio::fs::File::options().write(true).create_new(true).open(&p).await.map_err(nodus_store::Error::from)?;
        let (mut s, mut n) = (body.into_data_stream(), 0u64);
        while let Some(c) = timeout_at(until.min(Instant::now() + MAX_PAUSE).into(), s.next()).await.map_err(late)? {
            let c = c.map_err(|_| ApiError::new(StatusCode::BAD_REQUEST, "upload", "Die Übertragung wurde abgebrochen."))?;
            n += c.len() as u64;
            if n > MAX_UPLOAD {
                return Err(ApiError::invalid("file", "Die Datei ist zu groß."));
            }
            f.write_all(&c).await.map_err(nodus_store::Error::from)?;
        }
        f.flush().await.map_err(nodus_store::Error::from)?;
        drop(f);
        app.store.restore(&p, unlock(h).as_deref().map(|w| (&app.vault, w)), first).await?;
        tracing::info!("Hochgeladene Sicherung wiederhergestellt");
        Ok(StatusCode::NO_CONTENT)
    }
    .await;
    let _ = tokio::fs::remove_file(&p).await;
    r
}
