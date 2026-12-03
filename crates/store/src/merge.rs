//! Einträge zusammenführen und trennen. Jeder Schritt ist umkehrbar.
use crate::{
    entity::{exists, name_of, override_of, put_override, show},
    history::{note, Note},
    now,
    sync::rebuild,
    Error, Result, Store, Tx,
};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use std::collections::{BTreeMap, BTreeSet};

/// Feld, das bei beiden von Hand verschieden gesetzt ist.
#[derive(Serialize, Debug)]
pub struct Clash {
    pub field: String,
    pub from: Option<String>,
    pub into: Option<String>,
}

#[derive(Serialize, Debug)]
pub struct LinkInfo {
    pub id: i64,
    pub source: String,
    pub integration: String,
    pub record_type: String,
    pub name: String,
    pub present: bool,
    pub level: Option<String>,
    pub reason: Option<String>,
    pub first_seen: i64,
    pub last_seen: i64,
    /// Nicht zugeordnete Angaben der Quelle.
    pub extra: BTreeMap<String, String>,
}

#[derive(Serialize, Deserialize, Default)]
pub(crate) struct UndoMerge {
    from: i64,
    into: i64,
    /// Datensatz, Stufe, Begründung
    records: Vec<(i64, Option<String>, Option<String>)>,
    interfaces: Vec<i64>,
    uplinks: Vec<i64>,
    /// Feld, vorher, nachher
    fields: Vec<(String, Option<String>, String)>,
    tags: Vec<i64>,
    custom: Vec<(i64, String)>,
    /// Einträge, deren Host von Hand auf `from` stand.
    hosted: Vec<i64>,
    /// Entschiedene Trennungen, die auf das Ziel übergegangen sind.
    cases: Vec<i64>,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct UndoSplit {
    record: i64,
    old: i64,
    new: i64,
    level: Option<String>,
    reason: Option<String>,
}

#[derive(Serialize, Deserialize)]
pub(crate) struct UndoCase {
    case: i64,
}

async fn operation(tx: &mut Tx, kind: &str, title: &str, payload: &impl Serialize) -> Result<i64> {
    Ok(sqlx::query_scalar("INSERT INTO operation (type, at, title, payload) VALUES (?,?,?,?) RETURNING id").bind(kind).bind(now()).bind(title).bind(serde_json::to_string(payload)?).fetch_one(&mut **tx).await?)
}

async fn overrides(tx: &mut Tx, e: i64) -> Result<BTreeMap<String, String>> {
    Ok(sqlx::query("SELECT field, value FROM field_override WHERE entity_id = ?").bind(e).fetch_all(&mut **tx).await?.iter().map(|r| (r.get(0), r.get(1))).collect())
}

/// Einträge, deren Werte von diesem abhängen.
async fn dependants(tx: &mut Tx, e: i64) -> Result<BTreeSet<i64>> {
    Ok(sqlx::query_scalar("SELECT id FROM entity WHERE host_id = ?1 UNION SELECT entity_id FROM interface WHERE uplink_entity_id = ?1").bind(e).fetch_all(&mut **tx).await?.into_iter().collect())
}

async fn refresh(tx: &mut Tx, list: BTreeSet<i64>) -> Result<()> {
    for e in list {
        if exists(tx, e).await.is_ok() {
            rebuild(tx, e, None, now()).await?;
        }
    }
    Ok(())
}

impl Store {
    /// Felder, bei denen vor dem Zusammenführen eine Wahl nötig ist.
    pub async fn merge_preview(&self, into: i64, from: i64) -> Result<Vec<Clash>> {
        let mut tx = self.pool().await.begin().await?;
        exists(&mut tx, into).await?;
        exists(&mut tx, from).await?;
        let (a, b) = (overrides(&mut tx, from).await?, overrides(&mut tx, into).await?);
        let mut out = vec![];
        for (f, v) in a {
            if let Some(w) = b.get(&f).filter(|w| **w != v) {
                out.push(Clash { from: show(&mut tx, &f, Some(&v)).await?, into: show(&mut tx, &f, Some(w)).await?, field: f });
            }
        }
        Ok(out)
    }

    /// Führt `from` in `into` zusammen. `take` nennt Felder, bei denen der Wert von `from` gilt.
    pub async fn merge(&self, into: i64, from: i64, take: &[String]) -> Result<i64> {
        let _w = self.writer.lock().await;
        let mut tx = self.pool().await.begin().await?;
        let op = merge(&mut tx, into, from, take).await?;
        tx.commit().await?;
        self.touched();
        Ok(op)
    }

    /// Löst einen Datensatz aus einem Eintrag. Die Trennung wird gemerkt.
    pub async fn split(&self, record: i64) -> Result<(i64, i64)> {
        let _w = self.writer.lock().await;
        let mut tx = self.pool().await.begin().await?;
        let r = sqlx::query("SELECT entity_id, link_level, link_reason FROM source_record WHERE id = ?").bind(record).fetch_optional(&mut *tx).await?.ok_or(Error::NotFound)?;
        let old: i64 = r.get::<Option<i64>, _>(0).ok_or(Error::NotFound)?;
        let rest: i64 = sqlx::query_scalar("SELECT (SELECT COUNT(*) FROM source_record WHERE entity_id = ?1 AND id <> ?2) + (SELECT COUNT(*) FROM field_override WHERE entity_id = ?1) + (SELECT COUNT(*) FROM interface WHERE entity_id = ?1 AND origin = 'manual')").bind(old).bind(record).fetch_one(&mut *tx).await?;
        if rest == 0 {
            return Err(Error::invalid("record", "Der Eintrag besteht nur aus diesem Datensatz."));
        }
        let name = name_of(&mut tx, old).await?;
        let new: i64 = sqlx::query_scalar("INSERT INTO entity (created_at) VALUES (?) RETURNING id").bind(now()).fetch_one(&mut *tx).await?;
        sqlx::query("UPDATE source_record SET entity_id = ?, link_level = 'kept', link_reason = 'von Hand getrennt' WHERE id = ?").bind(new).bind(record).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO match_case (record_id, entity_id, state, created_at, decided_at) VALUES (?1,?2,'separate',?3,?3) ON CONFLICT (record_id, entity_id) DO UPDATE SET state = 'separate', decided_at = excluded.decided_at").bind(record).bind(old).bind(now()).execute(&mut *tx).await?;
        let mut list = dependants(&mut tx, old).await?;
        refresh(&mut tx, [old, new].into()).await?;
        list.retain(|e| *e != old && *e != new);
        refresh(&mut tx, list).await?;
        let op = operation(&mut tx, "split", &format!("{name} getrennt"), &UndoSplit { record, old, new, level: r.get(1), reason: r.get(2) }).await?;
        let other = name_of(&mut tx, new).await?;
        note(&mut tx, Note { entity: Some(old), subject: &name, kind: "split", field: None, old: None, new: Some(&other), op: Some(op) }).await?;
        tx.commit().await?;
        self.touched();
        Ok((new, op))
    }

    /// Entscheidet einen Vorschlag.
    pub async fn decide(&self, case: i64, join: bool) -> Result<i64> {
        let _w = self.writer.lock().await;
        let mut tx = self.pool().await.begin().await?;
        let r = sqlx::query("SELECT s.entity_id, m.entity_id, m.record_id FROM match_case m JOIN source_record s ON s.id = m.record_id WHERE m.id = ? AND m.state = 'open'").bind(case).fetch_optional(&mut *tx).await?.ok_or(Error::NotFound)?;
        let (own, target): (Option<i64>, i64) = (r.get(0), r.get(1));
        let own = own.ok_or(Error::NotFound)?;
        let op = if join {
            merge(&mut tx, target, own, &[]).await?
        } else {
            sqlx::query("UPDATE match_case SET state = 'separate', decided_at = ? WHERE id = ?").bind(now()).bind(case).execute(&mut *tx).await?;
            refresh(&mut tx, [own].into()).await?;
            let (a, b) = (name_of(&mut tx, own).await?, name_of(&mut tx, target).await?);
            let op = operation(&mut tx, "separate", &format!("{a} bleibt getrennt von {b}"), &UndoCase { case }).await?;
            note(&mut tx, Note { entity: Some(own), subject: &a, kind: "separate", field: None, old: None, new: Some(&b), op: Some(op) }).await?;
            op
        };
        tx.commit().await?;
        self.touched();
        Ok(op)
    }

    /// Datensätze eines Eintrags mit Begründung der Zuordnung.
    pub async fn links(&self, e: i64) -> Result<Vec<LinkInfo>> {
        let rows = sqlx::query("SELECT s.id, s.source, i.name, s.record_type, s.attrs, s.present, s.link_level, s.link_reason, s.first_seen, s.last_seen FROM source_record s JOIN integration i ON i.id = s.integration_id WHERE s.entity_id = ? ORDER BY s.id").bind(e).fetch_all(&self.pool().await).await?;
        Ok(rows
            .iter()
            .map(|r| {
                let rec: nodus_core::Record = serde_json::from_str(r.get(4)).unwrap_or_default();
                let label = rec.label();
                LinkInfo {
                    id: r.get(0),
                    source: r.get(1),
                    integration: r.get(2),
                    record_type: r.get(3),
                    name: label,
                    present: r.get(5),
                    level: r.get(6),
                    reason: r.get(7),
                    first_seen: r.get(8),
                    last_seen: r.get(9),
                    extra: rec.extra,
                }
            })
            .collect())
    }

    /// Zusatzangaben aller Datensätze je Eintrag. Noch gemeldete gehen vor.
    pub async fn extras(&self) -> Result<std::collections::HashMap<i64, std::collections::BTreeMap<String, String>>> {
        let rows = sqlx::query("SELECT entity_id, attrs FROM source_record WHERE entity_id IS NOT NULL ORDER BY present DESC, id").fetch_all(&self.pool().await).await?;
        let mut out: std::collections::HashMap<i64, std::collections::BTreeMap<String, String>> = Default::default();
        for r in rows {
            let rec: nodus_core::Record = serde_json::from_str(r.get(1)).unwrap_or_default();
            let e = out.entry(r.get(0)).or_default();
            for (k, v) in rec.extra {
                e.entry(k).or_insert(v);
            }
        }
        Ok(out)
    }

    /// Nur von Hand eingetragene Schnittstellen, zum Bearbeiten.
    pub async fn documented(&self, e: i64) -> Result<Vec<nodus_core::Interface>> {
        let mut tx = self.pool().await.begin().await?;
        Ok(crate::load::interfaces(&mut tx, Some(e)).await?.remove(&e).unwrap_or_default().into_iter().filter(|i| i.origin == "manual").collect())
    }
}

async fn merge(tx: &mut Tx, into: i64, from: i64, take: &[String]) -> Result<i64> {
    if into == from {
        return Err(Error::invalid("from", "Ein Eintrag lässt sich nicht mit sich selbst zusammenführen."));
    }
    for e in [into, from] {
        let merged: Option<i64> = sqlx::query_scalar("SELECT merged_into FROM entity WHERE id = ?").bind(e).fetch_optional(&mut **tx).await?.ok_or(Error::NotFound)?;
        if merged.is_some() {
            return Err(Error::NotFound);
        }
    }
    let (name, other) = (name_of(tx, into).await?, name_of(tx, from).await?);
    let mut u = UndoMerge { from, into, ..Default::default() };
    let mut list = dependants(tx, from).await?;

    let mine = overrides(tx, into).await?;
    for (f, v) in overrides(tx, from).await? {
        let old = mine.get(&f).cloned();
        // Sonst liefe einer auf dem anderen.
        if f == "host" && v == into.to_string() {
            continue;
        }
        if old.as_ref() != Some(&v) && (old.is_none() || take.contains(&f)) {
            put_override(tx, into, &f, Some(&v)).await?;
            u.fields.push((f, old, v));
        }
    }
    if mine.get("host").is_some_and(|h| *h == from.to_string()) {
        put_override(tx, into, "host", None).await?;
    }
    for r in sqlx::query("SELECT id, link_level, link_reason FROM source_record WHERE entity_id = ?").bind(from).fetch_all(&mut **tx).await? {
        u.records.push((r.get(0), r.get(1), r.get(2)));
    }
    sqlx::query("UPDATE source_record SET entity_id = ?, link_level = 'manual', link_reason = 'von Hand zusammengeführt' WHERE entity_id = ?").bind(into).bind(from).execute(&mut **tx).await?;
    // Schnittstellen, die es dort schon gibt, bleiben bei der Hülle.
    u.interfaces = sqlx::query_scalar("SELECT id FROM interface WHERE entity_id = ?1 AND origin = 'manual' AND (mac IS NULL OR mac NOT IN (SELECT mac FROM interface WHERE entity_id = ?2 AND origin = 'manual' AND mac IS NOT NULL))").bind(from).bind(into).fetch_all(&mut **tx).await?;
    for i in &u.interfaces {
        sqlx::query("UPDATE interface SET entity_id = ?, position = position + 100 WHERE id = ?").bind(into).bind(i).execute(&mut **tx).await?;
    }
    u.uplinks = sqlx::query_scalar("SELECT id FROM interface WHERE uplink_entity_id = ? AND origin = 'manual' AND entity_id <> ?").bind(from).bind(into).fetch_all(&mut **tx).await?;
    for i in &u.uplinks {
        sqlx::query("UPDATE interface SET uplink_entity_id = ? WHERE id = ?").bind(into).bind(i).execute(&mut **tx).await?;
    }
    u.tags = sqlx::query_scalar("SELECT tag_id FROM entity_tag WHERE entity_id = ?1 AND tag_id NOT IN (SELECT tag_id FROM entity_tag WHERE entity_id = ?2)").bind(from).bind(into).fetch_all(&mut **tx).await?;
    for t in &u.tags {
        sqlx::query("INSERT INTO entity_tag (entity_id, tag_id) VALUES (?,?)").bind(into).bind(t).execute(&mut **tx).await?;
    }
    for r in sqlx::query("SELECT field_id, value FROM custom_value WHERE entity_id = ?1 AND field_id NOT IN (SELECT field_id FROM custom_value WHERE entity_id = ?2)").bind(from).bind(into).fetch_all(&mut **tx).await? {
        let (f, v): (i64, String) = (r.get(0), r.get(1));
        sqlx::query("INSERT INTO custom_value (entity_id, field_id, value) VALUES (?,?,?)").bind(into).bind(f).bind(&v).execute(&mut **tx).await?;
        u.custom.push((f, v));
    }
    u.hosted = sqlx::query_scalar("SELECT entity_id FROM field_override WHERE field = 'host' AND value = ? AND entity_id <> ?").bind(from.to_string()).bind(into).fetch_all(&mut **tx).await?;
    sqlx::query("UPDATE field_override SET value = ? WHERE field = 'host' AND value = ?").bind(into.to_string()).bind(from.to_string()).execute(&mut **tx).await?;
    sqlx::query("DELETE FROM match_case WHERE state = 'open' AND (entity_id = ?1 OR record_id IN (SELECT id FROM source_record WHERE entity_id = ?2))").bind(from).bind(into).execute(&mut **tx).await?;
    u.cases = sqlx::query_scalar("SELECT id FROM match_case WHERE entity_id = ?1 AND state = 'separate' AND record_id NOT IN (SELECT record_id FROM match_case WHERE entity_id = ?2)").bind(from).bind(into).fetch_all(&mut **tx).await?;
    for c in &u.cases {
        sqlx::query("UPDATE match_case SET entity_id = ? WHERE id = ?").bind(into).bind(c).execute(&mut **tx).await?;
    }
    sqlx::query("UPDATE entity SET merged_into = ? WHERE id = ?").bind(into).bind(from).execute(&mut **tx).await?;

    list.extend(u.hosted.iter().copied());
    list.remove(&into);
    list.remove(&from);
    refresh(tx, [into].into()).await?;
    refresh(tx, list).await?;
    let op = operation(tx, "merge", &format!("{other} in {name} zusammengeführt"), &u).await?;
    let name = name_of(tx, into).await?;
    note(tx, Note { entity: Some(into), subject: &name, kind: "merged", field: None, old: Some(&other), new: None, op: Some(op) }).await?;
    Ok(op)
}

pub(crate) async fn undo_merge(tx: &mut Tx, u: UndoMerge) -> Result<()> {
    let (from, into) = (u.from, u.into);
    exists(tx, into).await?;
    exists(tx, from).await?;
    let mut list = dependants(tx, into).await?;
    sqlx::query("UPDATE entity SET merged_into = NULL WHERE id = ?").bind(from).execute(&mut **tx).await?;
    for (id, level, reason) in u.records {
        // Nach einer Trennung von Hand gehört der Datensatz nicht mehr hierher.
        sqlx::query("UPDATE source_record SET entity_id = ?, link_level = ?, link_reason = ? WHERE id = ? AND entity_id = ?").bind(from).bind(level).bind(reason).bind(id).bind(into).execute(&mut **tx).await?;
    }
    for i in u.interfaces {
        sqlx::query("UPDATE interface SET entity_id = ?, position = MAX(position - 100, 0) WHERE id = ? AND entity_id = ?").bind(from).bind(i).bind(into).execute(&mut **tx).await?;
    }
    for i in u.uplinks {
        sqlx::query("UPDATE interface SET uplink_entity_id = ? WHERE id = ? AND uplink_entity_id = ?").bind(from).bind(i).bind(into).execute(&mut **tx).await?;
    }
    for (f, old, new) in u.fields {
        // Danach von Hand geänderte Werte bleiben.
        if override_of(tx, into, &f).await?.as_ref() == Some(&new) {
            put_override(tx, into, &f, old.as_deref()).await?;
        }
    }
    for t in u.tags {
        sqlx::query("DELETE FROM entity_tag WHERE entity_id = ? AND tag_id = ?").bind(into).bind(t).execute(&mut **tx).await?;
    }
    for (f, v) in u.custom {
        sqlx::query("DELETE FROM custom_value WHERE entity_id = ? AND field_id = ? AND value = ?").bind(into).bind(f).bind(v).execute(&mut **tx).await?;
    }
    for e in &u.hosted {
        sqlx::query("UPDATE field_override SET value = ? WHERE entity_id = ? AND field = 'host' AND value = ?").bind(from.to_string()).bind(e).bind(into.to_string()).execute(&mut **tx).await?;
    }
    for c in u.cases {
        sqlx::query("UPDATE OR IGNORE match_case SET entity_id = ? WHERE id = ?").bind(from).bind(c).execute(&mut **tx).await?;
    }
    list.extend(u.hosted);
    list.remove(&into);
    list.remove(&from);
    refresh(tx, [from, into].into()).await?;
    refresh(tx, list).await?;
    let (a, b) = (name_of(tx, from).await?, name_of(tx, into).await?);
    note(tx, Note { entity: Some(into), subject: &b, kind: "split", field: None, old: None, new: Some(&a), op: None }).await
}

pub(crate) async fn undo_split(tx: &mut Tx, u: UndoSplit) -> Result<()> {
    exists(tx, u.old).await?;
    sqlx::query("UPDATE source_record SET entity_id = ?, link_level = ?, link_reason = ? WHERE id = ?").bind(u.old).bind(u.level).bind(u.reason).bind(u.record).execute(&mut **tx).await?;
    sqlx::query("DELETE FROM match_case WHERE record_id = ? AND entity_id = ?").bind(u.record).bind(u.old).execute(&mut **tx).await?;
    let mut list = dependants(tx, u.new).await?;
    if exists(tx, u.new).await.is_ok() && crate::sync::is_auto(tx, u.new).await? {
        sqlx::query("DELETE FROM entity WHERE id = ?").bind(u.new).execute(&mut **tx).await?;
    }
    list.remove(&u.new);
    list.insert(u.old);
    refresh(tx, list).await?;
    let name = name_of(tx, u.old).await?;
    note(tx, Note { entity: Some(u.old), subject: &name, kind: "undo", field: Some("split"), old: None, new: None, op: None }).await
}

pub(crate) async fn undo_case(tx: &mut Tx, u: UndoCase) -> Result<()> {
    sqlx::query("UPDATE match_case SET state = 'open', decided_at = NULL WHERE id = ?").bind(u.case).execute(&mut **tx).await?;
    let own: Option<i64> = sqlx::query_scalar("SELECT s.entity_id FROM match_case m JOIN source_record s ON s.id = m.record_id WHERE m.id = ?").bind(u.case).fetch_optional(&mut **tx).await?.flatten();
    refresh(tx, own.into_iter().collect()).await
}
