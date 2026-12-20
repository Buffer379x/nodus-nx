//! Sicherungsjobs. Beobachtet aus einer Anbindung oder von Hand eingetragen.
use crate::{
    history::{note_from, Note},
    misc::{clean_name, one},
    now, Error, Result, Store, Tx,
};
use nodus_core::{clean, time, Job};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use sqlx::Row;
use std::collections::{BTreeMap, HashSet};

const RUNS: i64 = 200;

#[derive(Serialize, Clone, Debug)]
pub struct BackupRun {
    pub at: i64,
    pub ok: bool,
    pub duration: Option<i64>,
    pub message: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct BackupJob {
    pub id: i64,
    pub integration: Option<String>,
    /// Noch in der Quelle vorhanden. Bei eigenen Jobs immer wahr.
    pub present: bool,
    pub observed: Option<Job>,
    pub manual: Map<String, Value>,
    pub entities: Vec<i64>,
    pub runs: Vec<BackupRun>,
}

impl BackupJob {
    pub fn name(&self) -> &str {
        self.manual.get("name").and_then(Value::as_str).or(self.observed.as_ref().map(|o| o.name.as_str())).unwrap_or_default()
    }
    /// Letzter beobachteter Lauf ist fehlgeschlagen.
    pub fn failed(&self) -> bool {
        self.present && self.runs.first().is_some_and(|r| !r.ok)
    }
}

#[derive(Deserialize)]
pub struct BackupJobInput {
    pub manual: Map<String, Value>,
    #[serde(default)]
    pub entities: Vec<i64>,
}

/// Nur bekannte Angaben mit passendem Typ, leere entfallen.
fn manual(input: Map<String, Value>, own: bool) -> Result<Map<String, Value>> {
    let mut out = Map::new();
    let bad = |m: &str| Err(Error::invalid("manual", m));
    for (k, v) in input {
        match k.as_str() {
            "name" | "description" | "keep" | "target" | "copy" | "note" | "restored_note" | "time" | "restored" => {
                if !own && matches!(k.as_str(), "name" | "time") {
                    continue;
                }
                let t = match &v {
                    Value::Null => continue,
                    Value::String(s) => s.trim().to_string(),
                    _ => return bad("Unbekannte Angabe."),
                };
                if t.is_empty() {
                    continue;
                }
                if t.chars().count() > if k == "note" { 4000 } else { 300 } {
                    return bad("Eine Angabe ist zu lang.");
                }
                let part = |a: usize, b: usize| t.get(a..b).and_then(|x| x.parse::<i64>().ok());
                let mut val = t.to_string();
                let ok = match k.as_str() {
                    "time" => t.len() == 5 && t.as_bytes()[2] == b':' && part(0, 2).is_some_and(|h| h < 24) && part(3, 5).is_some_and(|m| m < 60),
                    "restored" => {
                        if let Some((y, m, d)) = crate::smart::parse_eu_date(&t) {
                            val = format!("{y:04}-{m:02}-{d:02}");
                            true
                        } else {
                            t.len() == 10 && time::parse(&format!("{t}T00:00:00Z")).is_some()
                        }
                    }
                    _ => true,
                };
                if !ok {
                    return Err(Error::invalid(if k == "time" { "time" } else { "restored" }, "Bitte prüfen."));
                }
                out.insert(k, val.into());
            }
            "days" => {
                let Some(l) = v.as_array() else { return bad("Unbekannte Angabe.") };
                let mut d: Vec<u64> = l.iter().filter_map(Value::as_u64).filter(|d| *d < 7).collect();
                d.sort();
                d.dedup();
                if !d.is_empty() {
                    out.insert(k, json!(d));
                }
            }
            // Aus einer entfernten Anbindung übernommen.
            "next" | "repeat" => {
                out.insert(k, v);
            }
            _ => return bad("Unbekannte Angabe."),
        }
    }
    if own {
        let name = clean_name(out.get("name").and_then(Value::as_str).unwrap_or_default(), "name", 120)?;
        out.insert("name".into(), name.into());
    }
    Ok(out)
}

impl Store {
    pub async fn jobs(&self) -> Result<Vec<BackupJob>> {
        let mut tx = self.pool().await.begin().await?;
        let rows = sqlx::query("SELECT j.id, i.name, j.present, j.observed, j.manual, j.integration_id FROM backup_job j LEFT JOIN integration i ON i.id = j.integration_id ORDER BY j.id").fetch_all(&mut *tx).await?;
        let mut links: BTreeMap<i64, Vec<i64>> = BTreeMap::new();
        for r in sqlx::query("SELECT DISTINCT l.job_id, COALESCE(e.merged_into, e.id) FROM backup_job_entity l JOIN entity e ON e.id = l.entity_id").fetch_all(&mut *tx).await? {
            links.entry(r.get(0)).or_default().push(r.get(1));
        }
        let mut runs: BTreeMap<i64, Vec<BackupRun>> = BTreeMap::new();
        for r in sqlx::query("SELECT job_id, at, ok, duration, message FROM backup_run ORDER BY job_id, at DESC").fetch_all(&mut *tx).await? {
            let l = runs.entry(r.get(0)).or_default();
            if l.len() < 60 {
                l.push(BackupRun { at: r.get(1), ok: r.get(2), duration: r.get(3), message: r.get(4) });
            }
        }
        Ok(rows
            .iter()
            .map(|r| {
                let id: i64 = r.get(0);
                BackupJob {
                    id,
                    integration: r.get(1),
                    present: r.get(2),
                    observed: r.get::<Option<&str>, _>(3).and_then(|s| serde_json::from_str(s).ok()),
                    manual: serde_json::from_str(r.get(4)).unwrap_or_default(),
                    entities: links.remove(&id).unwrap_or_default(),
                    runs: runs.remove(&id).unwrap_or_default(),
                }
            })
            .collect())
    }

    pub async fn save_job(&self, id: Option<i64>, x: BackupJobInput) -> Result<i64> {
        let _w = self.writer.lock().await;
        let mut tx = self.pool().await.begin().await?;
        let own = match id {
            Some(id) => sqlx::query_scalar::<_, Option<i64>>("SELECT integration_id FROM backup_job WHERE id = ?").bind(id).fetch_optional(&mut *tx).await?.ok_or(Error::NotFound)?.is_none(),
            None => true,
        };
        let m = manual(x.manual, own)?;
        let text = serde_json::to_string(&m)?;
        let jid: i64 = match id {
            Some(id) => {
                sqlx::query("UPDATE backup_job SET manual = ? WHERE id = ?").bind(text).bind(id).execute(&mut *tx).await?;
                id
            }
            None => {
                let name = m["name"].as_str().unwrap_or_default().to_string();
                note_from(&mut tx, "manual", Note { entity: None, subject: &name, kind: "job", field: None, old: None, new: Some("angelegt"), op: None }).await?;
                sqlx::query_scalar("INSERT INTO backup_job (manual, created_at) VALUES (?, ?) RETURNING id").bind(text).bind(now()).fetch_one(&mut *tx).await?
            }
        };
        sqlx::query("DELETE FROM backup_job_entity WHERE job_id = ?").bind(jid).execute(&mut *tx).await?;
        for e in x.entities.into_iter().collect::<HashSet<_>>() {
            let known: Option<i64> = sqlx::query_scalar("SELECT id FROM entity WHERE id = ?").bind(e).fetch_optional(&mut *tx).await?;
            known.ok_or_else(|| Error::invalid("entities", "Einen Eintrag gibt es nicht mehr."))?;
            sqlx::query("INSERT INTO backup_job_entity (job_id, entity_id) VALUES (?, ?)").bind(jid).bind(e).execute(&mut *tx).await?;
        }
        tx.commit().await?;
        self.touched();
        Ok(jid)
    }

    /// Eigene und in der Quelle verschwundene Jobs.
    pub async fn delete_job(&self, id: i64) -> Result<()> {
        let j = self.jobs().await?.into_iter().find(|j| j.id == id).ok_or(Error::NotFound)?;
        if j.integration.is_some() && j.present {
            return Err(Error::invalid("id", "Dieser Job kommt aus Duplicati und wird dort gelöscht."));
        }
        let _w = self.writer.lock().await;
        let mut tx = self.pool().await.begin().await?;
        one(sqlx::query("DELETE FROM backup_job WHERE id = ?").bind(id).execute(&mut *tx).await?.rows_affected())?;
        note_from(&mut tx, "manual", Note { entity: None, subject: j.name(), kind: "job", field: None, old: Some("entfernt"), new: None, op: None }).await?;
        tx.commit().await?;
        self.touched();
        Ok(())
    }
}

/// Übernimmt die vollständige Liste einer Anbindung. Liefert, wie viel sich geändert hat.
pub(crate) async fn apply(tx: &mut Tx, integration: i64, jobs: &[Job]) -> Result<usize> {
    let mut changed = 0;
    let mut seen = HashSet::new();
    for j in jobs.iter().filter(|j| seen.insert(j.key.clone())) {
        let text = serde_json::to_string(j)?;
        let old = sqlx::query("SELECT id, observed, present FROM backup_job WHERE integration_id = ? AND external_key = ?").bind(integration).bind(&j.key).fetch_optional(&mut **tx).await?;
        let id: i64 = match old {
            Some(r) => {
                let id: i64 = r.get(0);
                if r.get::<Option<&str>, _>(1) != Some(text.as_str()) || !r.get::<bool, _>(2) {
                    sqlx::query("UPDATE backup_job SET observed = ?, present = 1 WHERE id = ?").bind(&text).bind(id).execute(&mut **tx).await?;
                    changed += 1;
                }
                id
            }
            None => {
                changed += 1;
                sqlx::query_scalar("INSERT INTO backup_job (integration_id, external_key, observed, created_at) VALUES (?, ?, ?, ?) RETURNING id").bind(integration).bind(&j.key).bind(&text).bind(now()).fetch_one(&mut **tx).await?
            }
        };
        if let Some(at) = j.started.or(j.finished) {
            run(tx, id, at, true, j.duration, None).await?;
        }
        if let Some(at) = j.error_at {
            run(tx, id, at, false, None, j.error.as_deref()).await?;
        }
        sqlx::query("DELETE FROM backup_run WHERE job_id = ?1 AND at NOT IN (SELECT at FROM backup_run WHERE job_id = ?1 ORDER BY at DESC LIMIT ?2)").bind(id).bind(RUNS).execute(&mut **tx).await?;
    }
    for r in sqlx::query("SELECT id, external_key FROM backup_job WHERE integration_id = ? AND present = 1").bind(integration).fetch_all(&mut **tx).await? {
        if !seen.contains(r.get::<&str, _>(1)) {
            sqlx::query("UPDATE backup_job SET present = 0 WHERE id = ?").bind(r.get::<i64, _>(0)).execute(&mut **tx).await?;
            changed += 1;
        }
    }
    Ok(changed)
}

async fn run(tx: &mut Tx, job: i64, at: i64, ok: bool, duration: Option<i64>, message: Option<&str>) -> Result<()> {
    sqlx::query("INSERT INTO backup_run (job_id, at, ok, duration, message) VALUES (?, ?, ?, ?, ?) ON CONFLICT (job_id, at) DO UPDATE SET ok = excluded.ok, duration = excluded.duration, message = excluded.message")
        .bind(job)
        .bind(at)
        .bind(ok)
        .bind(duration)
        .bind(message.map(clean))
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Vor dem Entfernen einer Anbindung: Jobs werden zu eigenen oder verschwinden mit ihr.
pub(crate) async fn release(tx: &mut Tx, integration: i64, keep: bool) -> Result<()> {
    if !keep {
        sqlx::query("DELETE FROM backup_job WHERE integration_id = ?").bind(integration).execute(&mut **tx).await?;
        return Ok(());
    }
    for r in sqlx::query("SELECT id, observed, manual FROM backup_job WHERE integration_id = ?").bind(integration).fetch_all(&mut **tx).await? {
        let o: Job = r.get::<Option<&str>, _>(1).and_then(|s| serde_json::from_str(s).ok()).unwrap_or_default();
        let mut m: Map<String, Value> = serde_json::from_str(r.get(2)).unwrap_or_default();
        let mut put = |k: &str, v: Value| {
            if !v.is_null() && !m.contains_key(k) {
                m.insert(k.into(), v);
            }
        };
        put("name", o.name.into());
        put("description", json!(o.description));
        put("keep", json!(o.keep));
        put("target", json!(o.target));
        put("next", json!(o.next));
        put("repeat", json!(o.repeat));
        if !o.days.is_empty() {
            put("days", json!(o.days));
        }
        sqlx::query("UPDATE backup_job SET integration_id = NULL, external_key = NULL, observed = NULL, present = 1, manual = ? WHERE id = ?").bind(serde_json::to_string(&m)?).bind(r.get::<i64, _>(0)).execute(&mut **tx).await?;
    }
    Ok(())
}
