//! Dokumentierte SMART-Testläufe je Datenträger.
use crate::{misc::one, now, Error, Result, Store};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use std::collections::BTreeMap;

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct SmartResult {
    pub entity_id: i64,
    pub status: String,
    pub note: Option<String>,
}

#[derive(Serialize, Clone, Debug)]
pub struct SmartTest {
    pub id: i64,
    /// EU-Format `dd.mm.yyyy`.
    pub test_date: String,
    pub kind: String,
    pub note: Option<String>,
    pub created_at: i64,
    pub archived_at: Option<i64>,
    pub results: Vec<SmartResult>,
}

#[derive(Deserialize, Debug)]
pub struct SmartTestInput {
    pub test_date: String,
    pub kind: String,
    pub note: Option<String>,
    #[serde(default)]
    pub results: Vec<SmartResult>,
}

/// Prüft EU-Datum `dd.mm.yyyy` und gibt `(jahr, monat, tag)` zurück.
pub fn parse_eu_date(s: &str) -> Option<(i32, u32, u32)> {
    let t = s.trim();
    if t.len() != 10 {
        return None;
    }
    let b = t.as_bytes();
    if b[2] != b'.' || b[5] != b'.' {
        return None;
    }
    let d: u32 = t[0..2].parse().ok()?;
    let m: u32 = t[3..5].parse().ok()?;
    let y: i32 = t[6..10].parse().ok()?;
    if !(1900..=2100).contains(&y) || !(1..=12).contains(&m) || d == 0 {
        return None;
    }
    let leap = (y % 4 == 0 && y % 100 != 0) || y % 400 == 0;
    let max = match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        _ => 28,
    };
    (d <= max).then_some((y, m, d))
}

fn check_input(input: SmartTestInput) -> Result<(String, String, Option<String>, Vec<SmartResult>)> {
    let date = input.test_date.trim().to_string();
    if parse_eu_date(&date).is_none() {
        return Err(Error::invalid("test_date", "Bitte ein gültiges Datum als dd.mm.yyyy eingeben."));
    }
    let kind = input.kind.trim().to_string();
    if kind.is_empty() || kind.chars().count() > 60 {
        return Err(Error::invalid("kind", "Bitte eine Testart eingeben (höchstens 60 Zeichen)."));
    }
    let note = input.note.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    if note.as_ref().is_some_and(|n| n.chars().count() > 2000) {
        return Err(Error::invalid("note", "Höchstens 2000 Zeichen."));
    }
    let mut results = Vec::with_capacity(input.results.len());
    for r in input.results {
        if !matches!(r.status.as_str(), "ok" | "warn" | "fail" | "none") {
            return Err(Error::invalid("results", "Unbekanntes Testergebnis."));
        }
        let rn = r.note.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        if rn.as_ref().is_some_and(|n| n.chars().count() > 300) {
            return Err(Error::invalid("results", "Kommentar höchstens 300 Zeichen."));
        }
        results.push(SmartResult { entity_id: r.entity_id, status: r.status, note: rn });
    }
    Ok((date, kind, note, results))
}

fn date_sort_key(d: &str) -> (i32, u32, u32) {
    parse_eu_date(d).unwrap_or((0, 0, 0))
}

impl Store {
    pub async fn smart_tests(&self) -> Result<Vec<SmartTest>> {
        let pool = self.pool().await;
        let rows = sqlx::query("SELECT id, test_date, kind, note, created_at, archived_at FROM smart_test ORDER BY id DESC")
            .fetch_all(&pool)
            .await?;
        let mut by_test: BTreeMap<i64, Vec<SmartResult>> = BTreeMap::new();
        for r in sqlx::query("SELECT test_id, entity_id, status, note FROM smart_test_result ORDER BY entity_id")
            .fetch_all(&pool)
            .await?
        {
            by_test.entry(r.get(0)).or_default().push(SmartResult {
                entity_id: r.get(1),
                status: r.get(2),
                note: r.get(3),
            });
        }
        let mut out: Vec<SmartTest> = rows
            .into_iter()
            .map(|r| {
                let id: i64 = r.get(0);
                SmartTest {
                    id,
                    test_date: r.get(1),
                    kind: r.get(2),
                    note: r.get(3),
                    created_at: r.get(4),
                    archived_at: r.get(5),
                    results: by_test.remove(&id).unwrap_or_default(),
                }
            })
            .collect();
        out.sort_by(|a, b| date_sort_key(&b.test_date).cmp(&date_sort_key(&a.test_date)).then_with(|| b.id.cmp(&a.id)));
        Ok(out)
    }

    pub async fn create_smart_test(&self, input: SmartTestInput) -> Result<i64> {
        let (date, kind, note, results) = check_input(input)?;
        let _w = self.writer.lock().await;
        let mut tx = self.pool().await.begin().await?;
        let id: i64 = sqlx::query_scalar("INSERT INTO smart_test (test_date, kind, note, created_at) VALUES (?, ?, ?, ?) RETURNING id")
            .bind(&date)
            .bind(&kind)
            .bind(&note)
            .bind(now())
            .fetch_one(&mut *tx)
            .await?;
        for r in results {
            let exists: Option<i64> = sqlx::query_scalar("SELECT id FROM entity WHERE id = ?").bind(r.entity_id).fetch_optional(&mut *tx).await?;
            if exists.is_some() {
                sqlx::query("INSERT OR REPLACE INTO smart_test_result (test_id, entity_id, status, note) VALUES (?, ?, ?, ?)")
                    .bind(id)
                    .bind(r.entity_id)
                    .bind(&r.status)
                    .bind(&r.note)
                    .execute(&mut *tx)
                    .await?;
            }
        }
        tx.commit().await?;
        self.touched();
        Ok(id)
    }

    pub async fn update_smart_test(&self, id: i64, input: SmartTestInput) -> Result<()> {
        let (date, kind, note, results) = check_input(input)?;
        let _w = self.writer.lock().await;
        let mut tx = self.pool().await.begin().await?;
        let res = sqlx::query("UPDATE smart_test SET test_date = ?, kind = ?, note = ? WHERE id = ?")
            .bind(&date)
            .bind(&kind)
            .bind(&note)
            .bind(id)
            .execute(&mut *tx)
            .await?;
        one(res.rows_affected())?;
        sqlx::query("DELETE FROM smart_test_result WHERE test_id = ?").bind(id).execute(&mut *tx).await?;
        for r in results {
            let exists: Option<i64> = sqlx::query_scalar("SELECT id FROM entity WHERE id = ?").bind(r.entity_id).fetch_optional(&mut *tx).await?;
            if exists.is_some() {
                sqlx::query("INSERT OR REPLACE INTO smart_test_result (test_id, entity_id, status, note) VALUES (?, ?, ?, ?)")
                    .bind(id)
                    .bind(r.entity_id)
                    .bind(&r.status)
                    .bind(&r.note)
                    .execute(&mut *tx)
                    .await?;
            }
        }
        tx.commit().await?;
        self.touched();
        Ok(())
    }

    pub async fn archive_smart_test(&self, id: i64, archived: bool) -> Result<()> {
        let _w = self.writer.lock().await;
        let at = archived.then(now);
        let r = sqlx::query("UPDATE smart_test SET archived_at = ? WHERE id = ?").bind(at).bind(id).execute(&self.pool().await).await?;
        one(r.rows_affected())?;
        self.touched();
        Ok(())
    }

    pub async fn delete_smart_test(&self, id: i64) -> Result<()> {
        let _w = self.writer.lock().await;
        let r = sqlx::query("DELETE FROM smart_test WHERE id = ?").bind(id).execute(&self.pool().await).await?;
        one(r.rows_affected())?;
        self.touched();
        Ok(())
    }
}
