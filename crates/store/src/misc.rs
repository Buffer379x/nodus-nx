use crate::{Error, Result, Store};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::Row;
use std::collections::BTreeMap;

#[derive(Serialize)]
pub struct View {
    pub id: i64,
    pub name: String,
    pub config: Value,
}

#[derive(Deserialize)]
pub struct ViewInput {
    pub name: String,
    pub config: Value,
}

#[derive(Deserialize)]
pub struct CustomFieldInput {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub options: Vec<String>,
}

pub(crate) fn clean_name(s: &str, field: &'static str, max: usize) -> Result<String> {
    let t = s.trim();
    if t.is_empty() {
        return Err(Error::invalid(field, "Bitte einen Namen eingeben."));
    }
    if t.chars().count() > max {
        return Err(Error::invalid(field, format!("Höchstens {max} Zeichen.")));
    }
    Ok(t.to_string())
}

impl Store {
    pub async fn settings(&self) -> Result<BTreeMap<String, Value>> {
        let rows = sqlx::query("SELECT key, value FROM setting").fetch_all(&self.pool().await).await?;
        Ok(rows.iter().filter_map(|r| Some((r.get(0), serde_json::from_str(r.get(1)).ok()?))).collect())
    }

    pub async fn set_setting(&self, key: &str, value: &Value) -> Result<()> {
        let _w = self.writer.lock().await;
        sqlx::query("INSERT INTO setting (key, value) VALUES (?, ?) ON CONFLICT (key) DO UPDATE SET value = excluded.value")
            .bind(key)
            .bind(value.to_string())
            .execute(&self.pool().await)
            .await?;
        Ok(())
    }

    pub async fn modules(&self) -> Result<BTreeMap<String, bool>> {
        let rows = sqlx::query("SELECT id, enabled FROM module").fetch_all(&self.pool().await).await?;
        Ok(rows.iter().map(|r| (r.get(0), r.get(1))).collect())
    }

    pub async fn set_module(&self, id: &str, on: bool) -> Result<()> {
        let _w = self.writer.lock().await;
        sqlx::query("INSERT INTO module (id, enabled) VALUES (?, ?) ON CONFLICT (id) DO UPDATE SET enabled = excluded.enabled")
            .bind(id)
            .bind(on)
            .execute(&self.pool().await)
            .await?;
        Ok(())
    }

    pub async fn views(&self) -> Result<Vec<View>> {
        let rows = sqlx::query("SELECT id, name, config FROM saved_view ORDER BY position, name COLLATE NOCASE").fetch_all(&self.pool().await).await?;
        Ok(rows.iter().map(|r| View { id: r.get(0), name: r.get(1), config: serde_json::from_str(r.get(2)).unwrap_or(Value::Null) }).collect())
    }

    pub async fn save_view(&self, id: Option<i64>, v: ViewInput) -> Result<i64> {
        let name = clean_name(&v.name, "name", 60)?;
        let config = v.config.to_string();
        if !v.config.is_object() || config.len() > 8000 {
            return Err(Error::invalid("config", "Die Ansicht ist ungültig."));
        }
        let _w = self.writer.lock().await;
        let pool = self.pool().await;
        let row = match id {
            Some(id) => sqlx::query_scalar("UPDATE saved_view SET name = ?, config = ? WHERE id = ? RETURNING id").bind(name).bind(config).bind(id).fetch_optional(&pool).await,
            None => {
                sqlx::query_scalar("INSERT INTO saved_view (name, config, position) SELECT ?, ?, COALESCE(MAX(position),0)+1 FROM saved_view RETURNING id")
                    .bind(name)
                    .bind(config)
                    .fetch_optional(&pool)
                    .await
            }
        };
        let id = row.map_err(|e| dup(e, "name", "Eine Ansicht mit diesem Namen gibt es schon."))?;
        self.touched();
        id.ok_or(Error::NotFound)
    }

    /// Eigene Reihenfolge. Nicht genannte Ansichten folgen dahinter.
    pub async fn order_views(&self, ids: &[i64]) -> Result<()> {
        let _w = self.writer.lock().await;
        let mut tx = self.pool().await.begin().await?;
        sqlx::query("UPDATE saved_view SET position = position + ?").bind(ids.len() as i64).execute(&mut *tx).await?;
        for (n, id) in ids.iter().enumerate() {
            one(sqlx::query("UPDATE saved_view SET position = ? WHERE id = ?").bind(n as i64).bind(id).execute(&mut *tx).await?.rows_affected())?;
        }
        tx.commit().await?;
        self.touched();
        Ok(())
    }

    pub async fn delete_view(&self, id: i64) -> Result<()> {
        let _w = self.writer.lock().await;
        one(sqlx::query("DELETE FROM saved_view WHERE id = ?").bind(id).execute(&self.pool().await).await?.rows_affected())?;
        self.touched();
        Ok(())
    }

    pub async fn rename_label(&self, tag: bool, id: i64, name: &str) -> Result<()> {
        let name = clean_name(name, "name", 60)?;
        let _w = self.writer.lock().await;
        let q = if tag { sqlx::query("UPDATE tag SET name = ? WHERE id = ?") } else { sqlx::query("UPDATE category SET name = ? WHERE id = ?") };
        let r = q.bind(name).bind(id).execute(&self.pool().await).await.map_err(|e| dup(e, "name", "Diesen Namen gibt es schon."))?;
        one(r.rows_affected())?;
        self.touched();
        Ok(())
    }

    pub async fn create_tag(&self, name: &str, color: Option<u8>) -> Result<i64> {
        let name = clean_name(name, "name", 60)?;
        if color.is_some_and(|c| c > 8) {
            return Err(Error::invalid("color", "Bitte eine der neun vorgegebenen Farben wählen."));
        }
        let color = i64::from(color.unwrap_or(0));
        let _w = self.writer.lock().await;
        let id = sqlx::query_scalar("INSERT INTO tag (name, color) VALUES (?, ?) RETURNING id")
            .bind(name)
            .bind(color)
            .fetch_one(&self.pool().await)
            .await
            .map_err(|e| dup(e, "name", "Diesen Namen gibt es schon."))?;
        self.touched();
        Ok(id)
    }

    /// `color`: `None` lässt die bisherige Farbe unverändert, `Some(None)` setzt Standardfarbe 0 (Grau), `Some(Some(i))` setzt sie.
    pub async fn update_tag(&self, id: i64, name: &str, color: Option<Option<u8>>) -> Result<()> {
        let name = clean_name(name, "name", 60)?;
        if matches!(color, Some(Some(c)) if c > 8) {
            return Err(Error::invalid("color", "Bitte eine der neun vorgegebenen Farben wählen."));
        }
        let _w = self.writer.lock().await;
        let r = match color {
            None => sqlx::query("UPDATE tag SET name = ? WHERE id = ?").bind(name).bind(id).execute(&self.pool().await).await,
            Some(c) => sqlx::query("UPDATE tag SET name = ?, color = ? WHERE id = ?").bind(name).bind(i64::from(c.unwrap_or(0))).bind(id).execute(&self.pool().await).await,
        }
        .map_err(|e| dup(e, "name", "Diesen Namen gibt es schon."))?;
        one(r.rows_affected())?;
        self.touched();
        Ok(())
    }

    pub async fn add_label(&self, tag: bool, name: &str) -> Result<i64> {
        let name = clean_name(name, "name", 60)?;
        let _w = self.writer.lock().await;
        let q = if tag { sqlx::query_scalar("INSERT INTO tag (name, color) VALUES (?, 0) RETURNING id") } else { sqlx::query_scalar("INSERT INTO category (name) VALUES (?) RETURNING id") };
        let id = q.bind(name).fetch_one(&self.pool().await).await.map_err(|e| dup(e, "name", "Diesen Namen gibt es schon."))?;
        self.touched();
        Ok(id)
    }

    pub async fn delete_label(&self, tag: bool, id: i64) -> Result<()> {
        let _w = self.writer.lock().await;
        let mut tx = self.pool().await.begin().await?;
        let q = if tag { sqlx::query("DELETE FROM tag WHERE id = ?") } else { sqlx::query("DELETE FROM category WHERE id = ?") };
        one(q.bind(id).execute(&mut *tx).await?.rows_affected())?;
        if !tag {
            sqlx::query("DELETE FROM field_override WHERE field = 'category' AND value = ?").bind(id.to_string()).execute(&mut *tx).await?;
        }
        tx.commit().await?;
        self.touched();
        Ok(())
    }

    pub async fn save_field(&self, id: Option<i64>, f: CustomFieldInput) -> Result<i64> {
        const TYPES: [&str; 6] = ["text", "number", "date", "url", "bool", "select"];
        let name = clean_name(&f.name, "name", 60)?;
        if !TYPES.contains(&f.kind.as_str()) {
            return Err(Error::invalid("type", "Unbekannter Feldtyp."));
        }
        let options: Vec<String> = f.options.iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect();
        if f.kind == "select" && options.is_empty() {
            return Err(Error::invalid("options", "Eine Auswahl braucht mindestens einen Wert."));
        }
        let options = serde_json::to_string(&options)?;
        let _w = self.writer.lock().await;
        let pool = self.pool().await;
        let msg = "Ein Feld mit diesem Namen gibt es schon.";
        let id = match id {
            // Der Typ bleibt, sonst passten vorhandene Werte nicht mehr.
            Some(id) => sqlx::query_scalar("UPDATE custom_field SET name = ?, options = ? WHERE id = ? RETURNING id").bind(name).bind(options).bind(id).fetch_optional(&pool).await,
            None => sqlx::query_scalar("INSERT INTO custom_field (name, type, options) VALUES (?,?,?) RETURNING id").bind(name).bind(f.kind).bind(options).fetch_optional(&pool).await,
        }
        .map_err(|e| dup(e, "name", msg))?;
        self.touched();
        id.ok_or(Error::NotFound)
    }

    pub async fn delete_field(&self, id: i64) -> Result<()> {
        let _w = self.writer.lock().await;
        one(sqlx::query("DELETE FROM custom_field WHERE id = ?").bind(id).execute(&self.pool().await).await?.rows_affected())?;
        self.touched();
        Ok(())
    }
}

pub(crate) fn one(n: u64) -> Result<()> {
    if n == 0 { Err(Error::NotFound) } else { Ok(()) }
}

pub(crate) fn dup(e: sqlx::Error, field: &'static str, msg: &str) -> Error {
    match Error::from(e) {
        Error::Conflict(_) => Error::invalid(field, msg),
        e => e,
    }
}
