use super::entities::{select, ListQuery};
use crate::{
    error::{ApiError, ApiResult},
    export::{self, Sheet},
    Shared,
};
use axum::{
    extract::{Query, State},
    http::{header, StatusCode},
    response::{IntoResponse, Response},
};
use nodus_store::{date, now, ChangeQuery};
use serde::Deserialize;
use serde_json::{json, Map, Value};

#[derive(Deserialize)]
pub struct ExportQuery {
    format: String,
    /// `view`, `all` oder `history`
    scope: String,
    #[serde(default)]
    q: String,
    #[serde(default)]
    sort: String,
    #[serde(default)]
    desc: bool,
    #[serde(default)]
    group: String,
    /// Spalten mit Komma getrennt, leer heißt alle.
    #[serde(default)]
    columns: String,
}

/// Verlauf in Blättern lesen, damit die Grenze einer Abfrage nicht abschneidet.
async fn changes(app: &Shared) -> ApiResult<Vec<nodus_store::Change>> {
    let mut out: Vec<nodus_store::Change> = vec![];
    loop {
        let page = app.store.changes(ChangeQuery { before: out.last().map(|c| c.id), limit: Some(500), ..Default::default() }).await?;
        if page.is_empty() {
            return Ok(out);
        }
        out.extend(page);
    }
}

/// Zeilen als Objekte mit lesbaren Schlüsseln.
fn rows(s: &Sheet) -> Value {
    s.rows
        .iter()
        .map(|r| {
            let o: Map<String, Value> = s
                .head
                .iter()
                .zip(r)
                .map(|(h, c)| {
                    let v = match c {
                        export::Cell::Text(t) => json!(t),
                        export::Cell::Number(n) if n.fract() == 0.0 => json!(*n as i64),
                        export::Cell::Number(n) => json!(n),
                        export::Cell::Empty => Value::Null,
                    };
                    (h.clone(), v)
                })
                .collect();
            Value::Object(o)
        })
        .collect()
}

pub async fn export(State(app): State<Shared>, Query(x): Query<ExportQuery>) -> ApiResult<Response> {
    let inv = app.store.inventory().await?;
    let at = now();
    let sheets = match x.scope.as_str() {
        "view" => {
            let q = ListQuery { q: x.q, sort: x.sort, desc: x.desc, group: x.group, ..Default::default() };
            let cols: Vec<String> = if x.columns.is_empty() { export::all_columns(&inv) } else { x.columns.split(',').map(Into::into).collect() };
            vec![export::inventory(&inv, &select(&inv, &q, at).0, &cols)]
        }
        "all" => {
            let mut s = export::everything(&inv);
            let jobs = app.store.jobs().await?;
            if !jobs.is_empty() {
                s.push(export::jobs(&inv, &jobs));
            }
            let pages = app.store.pages().await?;
            if !pages.is_empty() {
                s.push(export::pages(&pages));
            }
            s.push(export::history(&changes(&app).await?));
            s
        }
        "history" => vec![export::history(&changes(&app).await?)],
        _ => return Err(ApiError::invalid("scope", "Unbekannter Umfang.")),
    };
    let fail = |e: &dyn std::fmt::Display| {
        tracing::error!(error = %e, "Export fehlgeschlagen");
        ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "internal", "Der Export hat nicht geklappt.")
    };
    let (ext, mime, body) = match (x.format.as_str(), x.scope.as_str()) {
        ("xlsx", _) => ("xlsx", "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", export::xlsx(&sheets).map_err(|e| fail(&e))?),
        ("csv", "all") => ("zip", "application/zip", export::csv_zip(&sheets).map_err(|e| fail(&e))?),
        ("csv", _) => ("csv", "text/csv; charset=utf-8", export::csv(&sheets[0]).into_bytes()),
        ("json", scope) => {
            let mut j = json!({"format": "nodus-nx", "version": 1, "app": env!("CARGO_PKG_VERSION"), "exported_at": date::stamp(at), "scope": scope});
            if scope == "all" {
                j["tables"] = app.store.dump(true).await?;
            } else {
                j["rows"] = rows(&sheets[0]);
            }
            ("json", "application/json", serde_json::to_vec_pretty(&j).map_err(|e| fail(&e))?)
        }
        _ => return Err(ApiError::invalid("format", "Möglich sind xlsx, csv und json.")),
    };
    let what = match x.scope.as_str() {
        "view" => "ansicht",
        "history" => "verlauf",
        _ => "dokumentation",
    };
    let name = format!("nodus-nx-{what}-{}.{ext}", &date::stamp(at)[..10]);
    Ok(([(header::CONTENT_TYPE, mime.to_string()), (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{name}\"")), (header::CACHE_CONTROL, "no-store".into())], body).into_response())
}
