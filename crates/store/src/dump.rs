use crate::{Result, Store};
use nodus_core::ip;
use serde_json::{Map, Value};
use sqlx::{AssertSqlSafe, Column, Row, TypeInfo, ValueRef};

/// Nie im Export: Konto, Sitzungen, Verwaltung der Datenbank.
const SKIP: [&str; 2] = ["user", "session"];
/// Nie im Export: Zugangsdaten.
const SECRET: [&str; 2] = ["secret", "password"];

impl Store {
    /// Alle Tabellen als JSON. Neue Tabellen sind automatisch dabei.
    pub async fn dump(&self, history: bool) -> Result<Value> {
        let mut tx = self.pool().await.begin().await?;
        let tables: Vec<String> = sqlx::query_scalar("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite\\_%' ESCAPE '\\' AND name NOT LIKE '\\_%' ESCAPE '\\' ORDER BY name").fetch_all(&mut *tx).await?;
        let mut out = Map::new();
        for t in tables.iter().filter(|t| !SKIP.contains(&t.as_str()) && (history || !matches!(t.as_str(), "change" | "operation"))) {
            // Tabellennamen stammen aus dem Schema der Datenbank, das beim Wiederherstellen geprüft wird.
            let rows = sqlx::query(AssertSqlSafe(format!("SELECT * FROM \"{}\"", t.replace('"', "\"\"")))).fetch_all(&mut *tx).await?;
            let list: Vec<Value> = rows
                .iter()
                .map(|r| {
                    let mut o = Map::new();
                    for c in r.columns().iter().filter(|c| !SECRET.contains(&c.name())) {
                        o.insert(c.name().into(), value(r, c.name()));
                    }
                    Value::Object(o)
                })
                .collect();
            out.insert(t.clone(), list.into());
        }
        Ok(Value::Object(out))
    }
}

fn value(r: &sqlx::sqlite::SqliteRow, c: &str) -> Value {
    let Ok(raw) = r.try_get_raw(c) else { return Value::Null };
    if raw.is_null() {
        return Value::Null;
    }
    match raw.type_info().name() {
        "INTEGER" | "BOOLEAN" => r.try_get::<i64, _>(c).map_or(Value::Null, Into::into),
        "REAL" => r.try_get::<f64, _>(c).map_or(Value::Null, Into::into),
        "BLOB" => {
            let b: Vec<u8> = r.try_get(c).unwrap_or_default();
            if c.starts_with("ip") && let Some(a) = ip::from_bytes(&b) { a.to_string().into() } else { b.iter().map(|x| format!("{x:02x}")).collect::<String>().into() }
        }
        _ => r.try_get::<String, _>(c).map_or(Value::Null, Into::into),
    }
}
