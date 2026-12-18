use crate::{
    history::{note, Note},
    misc::{clean_name, dup, one},
    now, Error, Result, Store, Vault,
};
use nodus_core::clean;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::{sqlite::SqliteRow, Row};
use zeroize::Zeroizing;

/// Anbindung ohne Zugangsdaten.
#[derive(Serialize, Clone, Debug)]
pub struct Integration {
    pub id: i64,
    pub kind: String,
    pub name: String,
    pub base_url: String,
    pub has_secret: bool,
    pub tls_pin: Option<String>,
    pub enabled: bool,
    pub interval_min: i64,
    pub on_start: bool,
    pub options: Value,
    pub report: Option<Value>,
    pub checked_at: Option<i64>,
    pub passed: bool,
    pub state: String,
    pub diagnosis: Option<String>,
    pub message: Option<String>,
    pub last_run: Option<i64>,
    pub last_ok: Option<i64>,
    pub next_run: Option<i64>,
    pub failures: i64,
    pub records: i64,
}

#[derive(Deserialize, Default)]
pub struct IntegrationInput {
    pub kind: String,
    pub name: String,
    pub base_url: String,
    /// Leer lässt den vorhandenen Zugang unverändert.
    #[serde(default)]
    pub secret: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    #[serde(default = "five")]
    pub interval_min: i64,
    #[serde(default = "yes")]
    pub on_start: bool,
    #[serde(default)]
    pub options: Value,
}

fn yes() -> bool {
    true
}
fn five() -> i64 {
    5
}

#[derive(Serialize, Debug)]
pub struct SyncRun {
    pub id: i64,
    pub started: i64,
    pub finished: i64,
    pub origin: String,
    pub result: String,
    pub counts: Value,
    pub diagnosis: Option<String>,
    pub message: Option<String>,
}

/// Ergebnis eines Laufs für das Protokoll.
pub struct RunResult {
    pub started: i64,
    pub origin: &'static str,
    pub outcome: std::result::Result<(Value, Vec<String>), Failure>,
}

pub struct Failure {
    pub code: String,
    pub text: String,
    /// Kein Versuch mehr, bis jemand eingreift.
    pub pause: bool,
    /// Zugang abgelehnt: lange warten.
    pub auth: bool,
}

const COLS: &str = "SELECT i.id, i.kind, i.name, i.base_url, i.secret IS NOT NULL AS has_secret, i.tls_pin, i.enabled, i.interval_min, i.on_start, i.options, i.report, i.checked_at, i.passed, i.state, i.diagnosis, i.message, i.last_run, i.last_ok, i.next_run, i.failures, (SELECT COUNT(*) FROM source_record s WHERE s.integration_id = i.id AND s.present = 1) + (SELECT COUNT(*) FROM backup_job j WHERE j.integration_id = i.id AND j.present = 1) AS records FROM integration i";

fn read(r: &SqliteRow) -> Integration {
    Integration {
        id: r.get("id"),
        kind: r.get("kind"),
        name: r.get("name"),
        base_url: r.get("base_url"),
        has_secret: r.get("has_secret"),
        tls_pin: r.get("tls_pin"),
        enabled: r.get("enabled"),
        interval_min: r.get("interval_min"),
        on_start: r.get("on_start"),
        options: serde_json::from_str(r.get("options")).unwrap_or_default(),
        report: r.get::<Option<&str>, _>("report").and_then(|s| serde_json::from_str(s).ok()),
        checked_at: r.get("checked_at"),
        passed: r.get("passed"),
        state: r.get("state"),
        diagnosis: r.get("diagnosis"),
        message: r.get("message"),
        last_run: r.get("last_run"),
        last_ok: r.get("last_ok"),
        next_run: r.get("next_run"),
        failures: r.get("failures"),
        records: r.get("records"),
    }
}

/// Bindet einen Zugang an sein Ziel. Wer eine Sicherung verändert, kann ihn nicht an ein anderes System umleiten.
pub(crate) fn context(id: i64, kind: &str, base_url: &str, pin: Option<&str>) -> String {
    format!("integration:{id}\n{kind}\n{base_url}\n{}", pin.unwrap_or_default())
}

pub(crate) const SEALED: &str = "SELECT id, kind, base_url, tls_pin, secret, name FROM integration WHERE secret IS NOT NULL";

/// Öffnet eine Zeile aus [`SEALED`], auch in der Bindung bis Version 0.6.
pub(crate) fn open_row(vault: &Vault, r: &SqliteRow) -> (String, Option<Zeroizing<String>>) {
    let ctx = context(r.get(0), r.get(1), r.get(2), r.get(3));
    let plain = vault.open_sealed(&ctx, r.get(4)).or_else(|| vault.open_sealed(&format!("integration:{}", r.get::<i64, _>(0)), r.get(4)));
    (ctx, plain)
}

/// Wartezeit nach Fehlern in Minuten: 1, 2, 4 … 60.
pub fn backoff(failures: i64) -> i64 {
    (1i64 << (failures - 1).clamp(0, 6)).min(60)
}

impl Store {
    pub async fn integrations(&self) -> Result<Vec<Integration>> {
        let sql = format!("{COLS} ORDER BY i.name COLLATE NOCASE");
        Ok(sqlx::query(sqlx::AssertSqlSafe(sql)).fetch_all(&self.pool().await).await?.iter().map(read).collect())
    }

    pub async fn integration(&self, id: i64) -> Result<Integration> {
        let sql = format!("{COLS} WHERE i.id = ?");
        sqlx::query(sqlx::AssertSqlSafe(sql)).bind(id).fetch_optional(&self.pool().await).await?.as_ref().map(read).ok_or(Error::NotFound)
    }

    /// Anbindung mit Zugang im Klartext, nur für Abfragen. Beides aus einem Zugriff, damit nie ein neuer Zugang an ein altes Ziel geht.
    pub async fn with_secret(&self, vault: &Vault, id: i64) -> Result<(Integration, Option<Zeroizing<String>>)> {
        let sql = format!("{} WHERE i.id = ?", COLS.replacen("i.id,", "i.id, i.secret,", 1));
        let r = sqlx::query(sqlx::AssertSqlSafe(sql)).bind(id).fetch_optional(&self.pool().await).await?.ok_or(Error::NotFound)?;
        let i = read(&r);
        let plain = r.get::<Option<&[u8]>, _>("secret").and_then(|b| vault.open_sealed(&context(id, &i.kind, &i.base_url, i.tls_pin.as_deref()), b));
        Ok((i, plain))
    }

    /// Stellt Zugänge aus Version 0.6 und älter auf die Bindung an das Ziel um.
    pub async fn renew_secrets(&self, vault: &Vault) -> Result<()> {
        let _w = self.writer.lock().await;
        let mut tx = self.pool().await.begin().await?;
        for r in sqlx::query(SEALED).fetch_all(&mut *tx).await? {
            let (ctx, plain) = open_row(vault, &r);
            if let Some(p) = plain.filter(|_| vault.open_sealed(&ctx, r.get(4)).is_none()) {
                sqlx::query("UPDATE integration SET secret = ? WHERE id = ?").bind(vault.seal(&ctx, &p)?).bind(r.get::<i64, _>(0)).execute(&mut *tx).await?;
            }
        }
        Ok(tx.commit().await?)
    }

    pub async fn save_integration(&self, vault: &Vault, id: Option<i64>, x: IntegrationInput) -> Result<i64> {
        let name = clean_name(&x.name, "name", 60)?;
        if !(1..=1440).contains(&x.interval_min) {
            return Err(Error::invalid("interval_min", "Zwischen 1 Minute und 24 Stunden."));
        }
        if x.secret.chars().count() > 1000 || x.secret.chars().any(char::is_control) {
            return Err(Error::invalid("secret", "Der Zugang enthält unerlaubte Zeichen."));
        }
        let options = if x.options.is_object() { x.options } else { json!({}) };
        let msg = "Eine Anbindung mit diesem Namen gibt es schon.";
        let _w = self.writer.lock().await;
        let mut tx = self.pool().await.begin().await?;
        let iid: i64 = match id {
            Some(id) => {
                let old = sqlx::query("SELECT kind, base_url, options, secret IS NOT NULL FROM integration WHERE id = ?").bind(id).fetch_optional(&mut *tx).await?.ok_or(Error::NotFound)?;
                if old.get::<&str, _>(0) != x.kind {
                    return Err(Error::invalid("kind", "Die Art lässt sich nicht ändern."));
                }
                // Anderes Ziel: der Zugang geht nie ungefragt an ein anderes System, und die Prüfung gilt nicht mehr.
                let moved = old.get::<&str, _>(1) != x.base_url;
                if moved && x.secret.is_empty() && old.get::<bool, _>(3) {
                    return Err(Error::invalid("secret", "Die Adresse ist neu. Bitte den Zugang erneut eingeben."));
                }
                sqlx::query("UPDATE integration SET name=?, base_url=?, enabled=?, interval_min=?, on_start=?, options=? WHERE id=?")
                    .bind(&name)
                    .bind(&x.base_url)
                    .bind(x.enabled)
                    .bind(x.interval_min)
                    .bind(x.on_start)
                    .bind(options.to_string())
                    .bind(id)
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| dup(e, "name", msg))?;
                let before: Value = serde_json::from_str(old.get(2)).unwrap_or_default();
                if moved {
                    sqlx::query("UPDATE integration SET tls_pin = NULL WHERE id = ?").bind(id).execute(&mut *tx).await?;
                }
                if moved || !x.secret.is_empty() || before["site"] != options["site"] {
                    sqlx::query("UPDATE integration SET passed = 0, report = NULL, checked_at = NULL, state = 'new', diagnosis = NULL, message = NULL, failures = 0, next_run = NULL WHERE id = ?").bind(id).execute(&mut *tx).await?;
                }
                id
            }
            None => {
                let id: i64 = sqlx::query_scalar("INSERT INTO integration (kind, name, base_url, enabled, interval_min, on_start, options, created_at) VALUES (?,?,?,?,?,?,?,?) RETURNING id")
                    .bind(&x.kind)
                    .bind(&name)
                    .bind(&x.base_url)
                    .bind(x.enabled)
                    .bind(x.interval_min)
                    .bind(x.on_start)
                    .bind(options.to_string())
                    .bind(now())
                    .fetch_one(&mut *tx)
                    .await
                    .map_err(|e| dup(e, "name", msg))?;
                note(&mut tx, Note { entity: None, subject: &name, kind: "integration", field: None, old: None, new: Some(&x.kind), op: None }).await?;
                id
            }
        };
        if !x.secret.is_empty() {
            let pin: Option<String> = sqlx::query_scalar("SELECT tls_pin FROM integration WHERE id = ?").bind(iid).fetch_one(&mut *tx).await?;
            let sealed = vault.seal(&context(iid, &x.kind, &x.base_url, pin.as_deref()), &x.secret)?;
            sqlx::query("UPDATE integration SET secret = ? WHERE id = ?").bind(sealed).bind(iid).execute(&mut *tx).await?;
        }
        tx.commit().await?;
        self.touched();
        Ok(iid)
    }

    /// Fingerabdruck hinterlegen oder entfernen. Danach wird neu geprüft.
    pub async fn set_pin(&self, vault: &Vault, id: i64, pin: Option<&str>) -> Result<()> {
        if pin.is_some_and(|p| p.len() != 95 || !p.split(':').all(|x| x.len() == 2 && x.chars().all(|c| matches!(c, '0'..='9' | 'A'..='F')))) {
            return Err(Error::invalid("pin", "Das ist kein SHA-256-Fingerabdruck."));
        }
        let _w = self.writer.lock().await;
        let mut tx = self.pool().await.begin().await?;
        let old = sqlx::query(sqlx::AssertSqlSafe(format!("{SEALED} AND id = ?"))).bind(id).fetch_optional(&mut *tx).await?;
        one(sqlx::query("UPDATE integration SET tls_pin = ?, passed = 0, state = 'new', diagnosis = NULL, message = NULL, failures = 0, next_run = NULL WHERE id = ?").bind(pin).bind(id).execute(&mut *tx).await?.rows_affected())?;
        // Der Fingerabdruck gehört zur Bindung des Zugangs.
        if let Some(r) = old {
            let plain = open_row(vault, &r).1;
            if let Some(p) = plain {
                let sealed = vault.seal(&context(id, r.get(1), r.get(2), pin), &p)?;
                sqlx::query("UPDATE integration SET secret = ? WHERE id = ?").bind(sealed).bind(id).execute(&mut *tx).await?;
            }
        }
        Ok(tx.commit().await?)
    }

    /// Gilt nur, wenn Ziel und Zugang seit Beginn der Prüfung unverändert sind.
    pub async fn save_report(&self, i: &Integration, report: &Value, passed: bool) -> Result<()> {
        let id = i.id;
        let _w = self.writer.lock().await;
        sqlx::query("UPDATE integration SET report = ?1, checked_at = ?2, passed = ?3, state = CASE WHEN ?3 THEN CASE state WHEN 'ok' THEN 'ok' ELSE 'new' END ELSE state END, failures = 0, next_run = CASE WHEN ?3 THEN 0 ELSE next_run END WHERE id = ?4 AND base_url = ?5 AND tls_pin IS ?6")
            .bind(report.to_string())
            .bind(now())
            .bind(passed)
            .bind(id)
            .bind(&i.base_url)
            .bind(&i.tls_pin)
            .execute(&self.pool().await)
            .await?;
        if passed {
            sqlx::query("UPDATE integration SET diagnosis = NULL, message = NULL WHERE id = ? AND state = 'new'").bind(id).execute(&self.pool().await).await?;
        }
        Ok(())
    }

    /// Fällige Anbindungen. Ohne bestandene Prüfung nie.
    pub async fn due(&self) -> Result<Vec<i64>> {
        Ok(sqlx::query_scalar("SELECT id FROM integration WHERE enabled = 1 AND passed = 1 AND state <> 'paused' AND (kind <> 'duplicati' OR EXISTS (SELECT 1 FROM module WHERE id = 'backup' AND enabled = 1)) AND COALESCE(next_run, 0) <= ? ORDER BY COALESCE(next_run, 0)").bind(now()).fetch_all(&self.pool().await).await?)
    }

    /// Nach dem Start: sofort abgleichen, wo gewünscht.
    pub async fn wake(&self) -> Result<()> {
        let _w = self.writer.lock().await;
        sqlx::query("UPDATE integration SET next_run = CASE WHEN on_start = 1 AND COALESCE(diagnosis, '') NOT IN ('unauthorized','forbidden') THEN 0 ELSE ? + interval_min * 60000 END WHERE next_run IS NOT NULL").bind(now()).execute(&self.pool().await).await?;
        Ok(())
    }

    /// Schreibt Protokoll und Zustand. Beginn und Ende einer Störung kommen in den Verlauf.
    pub async fn finish_run(&self, id: i64, r: RunResult) -> Result<()> {
        let _w = self.writer.lock().await;
        let mut tx = self.pool().await.begin().await?;
        let row = sqlx::query("SELECT name, state, interval_min, failures, kind FROM integration WHERE id = ?").bind(id).fetch_optional(&mut *tx).await?.ok_or(Error::NotFound)?;
        let (name, before, interval, failures, kind): (String, String, i64, i64, String) = (row.get(0), row.get(1), row.get(2), row.get(3), row.get(4));
        let at = now();
        let (result, counts, code, text, state, next, fails) = match &r.outcome {
            Ok((counts, gaps)) => {
                let text = (!gaps.is_empty()).then(|| clean(&gaps.join(" ")));
                (if gaps.is_empty() { "ok" } else { "partial" }, counts.to_string(), None, text, "ok", at + interval * 60_000, 0)
            }
            Err(f) => {
                let n = failures + 1;
                let wait = if f.auth { 60 } else { backoff(n) };
                // Streuung, damit mehrere Anbindungen nicht im Takt laufen.
                let jitter = i64::from(crate::vault::random::<1>()?[0]) * 40;
                ("error", "{}".into(), Some(f.code.clone()), Some(clean(&f.text)), if f.pause { "paused" } else { "error" }, at + wait * 60_000 + jitter, n)
            }
        };
        sqlx::query("INSERT INTO sync_run (integration_id, started, finished, origin, result, counts, diagnosis, message) VALUES (?,?,?,?,?,?,?,?)")
            .bind(id)
            .bind(r.started)
            .bind(at)
            .bind(r.origin)
            .bind(result)
            .bind(counts)
            .bind(&code)
            .bind(&text)
            .execute(&mut *tx)
            .await?;
        sqlx::query("DELETE FROM sync_run WHERE integration_id = ?1 AND id <= (SELECT id FROM sync_run WHERE integration_id = ?1 ORDER BY id DESC LIMIT 1 OFFSET 200)").bind(id).execute(&mut *tx).await?;
        if r.origin == "disks" {
            // Einmalige Disk-Abfrage protokolliert sich, ohne den Plan-Abgleich zu beeinflussen.
            tx.commit().await?;
            self.touched();
            return Ok(());
        }
        sqlx::query("UPDATE integration SET state = ?1, diagnosis = ?2, message = ?3, last_run = ?4, last_ok = CASE WHEN ?1 = 'ok' THEN ?4 ELSE last_ok END, next_run = ?5, failures = ?6 WHERE id = ?7")
            .bind(state)
            .bind(&code)
            .bind(&text)
            .bind(at)
            .bind(next)
            .bind(fails)
            .bind(id)
            .execute(&mut *tx)
            .await?;
        let broken = |s: &str| matches!(s, "error" | "paused");
        let changed = broken(&before) != broken(state);
        if changed {
            let t = text.as_deref().filter(|_| broken(state));
            let n = Note { entity: None, subject: &name, kind: "integration", field: Some(if broken(state) { "error" } else { "ok" }), old: None, new: t, op: None };
            crate::history::note_from(&mut tx, &kind, n).await?;
        }
        tx.commit().await?;
        if changed || before != state {
            self.touched();
        }
        Ok(())
    }

    pub async fn runs(&self, id: i64) -> Result<Vec<SyncRun>> {
        let rows = sqlx::query("SELECT id, started, finished, origin, result, counts, diagnosis, message FROM sync_run WHERE integration_id = ? ORDER BY id DESC LIMIT 50").bind(id).fetch_all(&self.pool().await).await?;
        Ok(rows
            .iter()
            .map(|r| SyncRun {
                id: r.get(0),
                started: r.get(1),
                finished: r.get(2),
                origin: r.get(3),
                result: r.get(4),
                counts: serde_json::from_str(r.get(5)).unwrap_or_default(),
                diagnosis: r.get(6),
                message: r.get(7),
            })
            .collect())
    }

    /// Namen der Anbindungen, deren Zugang sich mit diesem Schlüssel nicht öffnen lässt.
    pub async fn locked(&self, vault: &Vault) -> Result<Vec<String>> {
        let rows = sqlx::query(SEALED).fetch_all(&self.pool().await).await?;
        Ok(rows.iter().filter(|r| open_row(vault, r).1.is_none()).map(|r| r.get(5)).collect())
    }
}
