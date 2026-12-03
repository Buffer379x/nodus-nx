use crate::{now, Result, Store, Tx};
use serde::{Deserialize, Serialize};
use sqlx::{AssertSqlSafe, Row};

#[derive(Serialize, Debug)]
pub struct Change {
    pub id: i64,
    pub at: i64,
    pub entity_id: Option<i64>,
    pub subject: String,
    /// created, changed, archived, restored, deleted, bulk, undo
    pub kind: String,
    pub field: Option<String>,
    pub old: Option<String>,
    pub new: Option<String>,
    pub source: String,
    pub operation_id: Option<i64>,
    pub undoable: bool,
}

#[derive(Deserialize, Default, Debug)]
pub struct ChangeQuery {
    pub entity: Option<i64>,
    /// Einträge, die auf diesem Host laufen, gehören dazu.
    #[serde(default)]
    pub with_children: bool,
    pub kind: Option<String>,
    pub source: Option<String>,
    pub text: Option<String>,
    pub before: Option<i64>,
    pub limit: Option<i64>,
}

pub(crate) struct Note<'a> {
    pub entity: Option<i64>,
    pub subject: &'a str,
    pub kind: &'a str,
    pub field: Option<&'a str>,
    pub old: Option<&'a str>,
    pub new: Option<&'a str>,
    pub op: Option<i64>,
}

pub(crate) async fn note(tx: &mut Tx, n: Note<'_>) -> Result<()> {
    note_from(tx, "manual", n).await
}

pub(crate) async fn note_from(tx: &mut Tx, source: &str, n: Note<'_>) -> Result<()> {
    sqlx::query("INSERT INTO change (at, entity_id, subject, kind, field, old, new, operation_id, source) VALUES (?,?,?,?,?,?,?,?,?)")
        .bind(now())
        .bind(n.entity)
        .bind(n.subject)
        .bind(n.kind)
        .bind(n.field)
        .bind(n.old)
        .bind(n.new)
        .bind(n.op)
        .bind(source)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

impl Store {
    pub async fn changes(&self, q: ChangeQuery) -> Result<Vec<Change>> {
        let mut sql = String::from(
            "SELECT c.id, c.at, c.entity_id, COALESCE(NULLIF(e.name,''), c.subject), c.kind, c.field, c.old, c.new, c.source, c.operation_id, \
             (o.id IS NOT NULL AND o.undone_at IS NULL) FROM change c LEFT JOIN entity e ON e.id=c.entity_id LEFT JOIN operation o ON o.id=c.operation_id WHERE 1=1",
        );
        // Nur feste Textbausteine, alle Werte werden gebunden.
        if q.entity.is_some() {
            sql.push_str(if q.with_children { " AND (c.entity_id = ?1 OR e.host_id = ?1)" } else { " AND c.entity_id = ?1" });
        }
        if q.kind.is_some() {
            sql.push_str(" AND c.kind = ?2");
        }
        if q.source.is_some() {
            sql.push_str(" AND c.source = ?3");
        }
        if q.text.is_some() {
            sql.push_str(" AND instr(lower(COALESCE(e.name,'')||' '||c.subject||' '||COALESCE(c.old,'')||' '||COALESCE(c.new,'')), lower(?4)) > 0");
        }
        if q.before.is_some() {
            sql.push_str(" AND c.id < ?5");
        }
        sql.push_str(" ORDER BY c.id DESC LIMIT ?6");
        let rows = sqlx::query(AssertSqlSafe(sql))
            .bind(q.entity)
            .bind(q.kind)
            .bind(q.source)
            .bind(q.text)
            .bind(q.before)
            .bind(q.limit.unwrap_or(100).clamp(1, 500))
            .fetch_all(&self.pool().await)
            .await?;
        Ok(rows
            .iter()
            .map(|r| Change {
                id: r.get(0),
                at: r.get(1),
                entity_id: r.get(2),
                subject: r.get(3),
                kind: r.get(4),
                field: r.get(5),
                old: r.get(6),
                new: r.get(7),
                source: r.get(8),
                operation_id: r.get(9),
                undoable: r.get(10),
            })
            .collect())
    }

    /// Entfernt alte Einträge aus dem Verlauf und abgelaufene Sitzungen.
    pub async fn prune(&self, history_days: i64) -> Result<u64> {
        let _w = self.writer.lock().await;
        let pool = self.pool().await;
        let cut = now() - history_days.max(1) * 86_400_000;
        let n = sqlx::query("DELETE FROM change WHERE at < ?").bind(cut).execute(&pool).await?.rows_affected();
        sqlx::query("DELETE FROM operation WHERE at < ?").bind(cut).execute(&pool).await?;
        sqlx::query("DELETE FROM session WHERE expires_at < ?").bind(now()).execute(&pool).await?;
        Ok(n)
    }
}
