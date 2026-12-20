//! Beobachtungen einer Quelle übernehmen. Ablauf und Regeln: docs/SYNCHRONIZATION.md.
use crate::{
    entity::{name_of, resolve_entity},
    history::{note_from, Note},
    load, network, now, Error, Result, Store, Tx,
};
use nodus_core::{
    ip, locate,
    matching::{decide, Context, Decision, Match},
    state, Cidr, Id, ObsNetwork, Record, Snapshot, FLUSH_MS,
};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::{Row, SqlitePool};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    net::IpAddr,
};

/// Stand der berechneten Schnittstellen und Adressen. Steigt, wenn sich ihre Berechnung ändert; beim Start wird dann alles neu berechnet.
const DERIVED: &str = "2";

#[derive(Serialize, Default, Debug, PartialEq)]
pub struct Counts {
    pub records: usize,
    pub created: usize,
    pub changed: usize,
    pub linked: usize,
    pub cases: usize,
    pub gone: usize,
    pub networks: usize,
    #[serde(skip_serializing_if = "none")]
    pub jobs: usize,
    /// Arten, bei denen auffällig viel fehlt. Dort wurde noch nichts geändert.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub waiting: Vec<String>,
}

fn none(n: &usize) -> bool {
    *n == 0
}

struct Row_ {
    id: i64,
    kind: String,
    key: String,
    hash: Vec<u8>,
    present: bool,
    missed: i64,
    entity: Option<i64>,
    level: Option<String>,
    last_seen: i64,
}

/// Läufe, nach denen ein fehlender Datensatz als verschwunden gilt.
fn patience(kind: &str) -> i64 {
    match kind {
        "client" | "device" => 2,
        _ => 3,
    }
}

/// So lange bleibt ein verschwundener Client mit zufälliger MAC als zuletzt gesehen stehen.
pub const TIDY_MS: i64 = 24 * 3_600_000;

/// Lokal verwaltete MAC: Docker, VMs und private WLAN-Adressen vergeben sie neu, als Merkmal taugt sie nach dem Verschwinden nicht mehr.
fn local_mac(mac: &str) -> bool {
    u8::from_str_radix(mac.get(..2).unwrap_or(""), 16).is_ok_and(|b| b & 2 != 0)
}

impl Store {
    /// Entfernt Clients mit zufälliger MAC, die seit einem Tag fehlen, und automatische Einträge, die dadurch leer werden.
    /// Bleibt stehen: von Hand Verbundenes, und ein Eintrag mit eigenen Angaben, der sonst nichts Aktuelles hat, damit er sein Gerät wiedererkennt.
    /// Gibt die Zahl entfernter Datensätze und Einträge zurück.
    pub async fn tidy(&self) -> Result<(usize, usize)> {
        let _w = self.writer.lock().await;
        let pool = self.pool().await;
        let at = now();
        // Entscheidungen „getrennt“ hängen am Datensatz und gingen mit ihm verloren.
        let rows = sqlx::query(
            "SELECT id, entity_id, attrs, source FROM source_record s WHERE record_type = 'client' AND present = 0 AND gone_at < ? AND COALESCE(link_level, '') NOT IN ('manual','kept') \
             AND NOT EXISTS (SELECT 1 FROM match_case m WHERE m.record_id = s.id AND m.state = 'separate') ORDER BY last_seen DESC",
        )
        .bind(at - TIDY_MS)
        .fetch_all(&pool)
        .await?;
        let pages: Vec<String> = sqlx::query_scalar("SELECT body FROM page").fetch_all(&pool).await?;
        let linked: HashSet<i64> = pages.iter().flat_map(|b| crate::pages::linked(b)).collect();
        let mut rd = pool.begin().await?;
        let mut gone: Vec<(i64, Option<i64>, String)> = vec![];
        // Einträge mit eigenen Angaben ohne aktuelle Quelle: Ihr jüngster Datensatz bleibt.
        let mut spared: HashSet<i64> = HashSet::new();
        for r in &rows {
            let Ok(rec) = serde_json::from_str::<Record>(r.get(2)) else { continue };
            let macs: Vec<&str> = rec.interfaces.iter().filter_map(|i| i.mac.as_deref()).collect();
            if macs.is_empty() || !macs.iter().all(|m| local_mac(m)) {
                continue;
            }
            let e: Option<i64> = r.get(1);
            if let Some(e) = e {
                let current: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM source_record WHERE entity_id = ? AND present = 1").bind(e).fetch_one(&mut *rd).await?;
                if current == 0 && !disposable(&mut rd, e, &linked).await? && spared.insert(e) {
                    continue;
                }
            }
            gone.push((r.get(0), e, r.get(3)));
        }
        drop(rd);
        if gone.is_empty() {
            return Ok((0, 0));
        }
        // Die erste Bereinigung nach dem Update kann viel entfernen. Vor der Transaktion, damit die Sicherung nichts aufhält.
        if sqlx::query_scalar::<_, String>("SELECT value FROM setting WHERE key = 'tidied'").fetch_optional(&pool).await?.is_none() {
            let f = crate::backup::snapshot_file(&self.db_path(), &self.dir, "migration", None).await?;
            tracing::info!(file = %f, "Sicherung vor der ersten Bereinigung erstellt");
        }
        let mut tx = pool.begin().await?;
        let mut entities: BTreeMap<i64, String> = BTreeMap::new();
        for (id, e, source) in &gone {
            sqlx::query("DELETE FROM source_record WHERE id = ?").bind(id).execute(&mut *tx).await?;
            if let Some(e) = e {
                entities.insert(*e, source.clone());
            }
        }
        let mut removed = 0;
        for (e, source) in entities {
            let left: i64 = sqlx::query_scalar(
                "SELECT (SELECT COUNT(*) FROM source_record WHERE entity_id = ?1) + (SELECT COUNT(*) FROM entity WHERE host_id = ?1) + (SELECT COUNT(*) FROM field_override WHERE field = 'host' AND value = ?2) \
                 + (SELECT COUNT(*) FROM interface WHERE uplink_entity_id = ?1)",
            )
            .bind(e)
            .bind(e.to_string())
            .fetch_one(&mut *tx)
            .await?;
            if left == 0 && disposable(&mut tx, e, &linked).await? {
                let name = name_of(&mut tx, e).await?;
                sqlx::query("DELETE FROM entity WHERE id = ?").bind(e).execute(&mut *tx).await?;
                note_from(&mut tx, &source, Note { entity: None, subject: &name, kind: "deleted", field: None, old: None, new: None, op: None }).await?;
                removed += 1;
            } else {
                rebuild(&mut tx, e, None, at).await?;
            }
        }
        sqlx::query("INSERT INTO setting (key, value) VALUES ('tidied', '1') ON CONFLICT (key) DO NOTHING").execute(&mut *tx).await?;
        tx.commit().await?;
        self.touched();
        tracing::info!(records = gone.len(), entries = removed, "Verschwundene Clients aufgeräumt");
        Ok((gone.len(), removed))
    }


    /// Übernimmt einen Abgleich in einer Transaktion.
    pub async fn apply(&self, integration: i64, snap: Snapshot) -> Result<Counts> {
        let _w = self.writer.lock().await;
        let mut tx = self.pool().await.begin().await?;
        let at = now();
        let row = sqlx::query("SELECT kind, options, guard FROM integration WHERE id = ?").bind(integration).fetch_optional(&mut *tx).await?.ok_or(Error::NotFound)?;
        let source: String = row.get(0);
        let options: Value = serde_json::from_str(row.get(1)).unwrap_or_default();
        let mut guard: BTreeMap<String, i64> = serde_json::from_str(row.get(2)).unwrap_or_default();
        let mut s = Sync { tx, integration, source, options, at, counts: Counts { records: snap.records.len(), ..Default::default() }, dirty: BTreeSet::new(), fresh: BTreeSet::new(), due: vec![], stale: false };

        let mut known: HashMap<(String, String), Row_> = s.rows().await?.into_iter().map(|r| ((r.kind.clone(), r.key.clone()), r)).collect();
        let mut seen = HashSet::new();
        for r in &snap.records {
            if !seen.insert((r.kind.clone(), r.key.clone())) {
                continue;
            }
            s.upsert(r, known.remove(&(r.kind.clone(), r.key.clone()))).await?;
        }
        // Übrig sind Datensätze, die diesmal fehlen.
        let mut missing: BTreeMap<String, Vec<Row_>> = BTreeMap::new();
        for r in known.into_values().filter(|r| r.present && snap.complete.contains(r.kind.as_str())) {
            missing.entry(r.kind.clone()).or_default().push(r);
        }
        for kind in &snap.complete {
            let list = missing.remove(*kind).unwrap_or_default();
            let total: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM source_record WHERE integration_id = ? AND record_type = ? AND present = 1").bind(integration).bind(kind).fetch_one(&mut *s.tx).await?;
            let wait = guard.entry(kind.to_string()).or_default();
            if list.len() >= 5 && list.len() as i64 * 10 > total * 3 && *wait < 2 {
                *wait += 1;
                s.counts.waiting.push(kind.to_string());
                continue;
            }
            if list.is_empty() {
                *wait = 0;
            }
            for r in list {
                s.miss(r).await?;
            }
        }
        sqlx::query("UPDATE integration SET guard = ? WHERE id = ?").bind(serde_json::to_string(&guard)?).bind(integration).execute(&mut *s.tx).await?;
        s.networks(&snap.networks).await?;
        // Erst Clients zu ihren Gästen, damit kein Container einem Client-Eintrag folgt, der nur aus seiner neuen MAC besteht.
        s.owners().await?;
        s.link().await?;
        s.settle().await?;
        let flushed = s.flush().await?;
        if let Some(jobs) = &snap.jobs {
            s.counts.records += jobs.len();
            s.counts.jobs = crate::jobs::apply(&mut s.tx, integration, jobs).await?;
        }
        let changed = s.stale || s.counts.jobs + s.counts.created + s.counts.changed + s.counts.linked + s.counts.cases + s.counts.gone + s.counts.networks > 0;
        s.tx.commit().await?;
        // Auch neue Zeitstempel verwerfen die Momentaufnahme, sonst zeigt sie veraltete Beobachtungen.
        if changed || flushed {
            self.touched();
        }
        Ok(s.counts)
    }

    /// Berechnet alle Einträge einer Anbindung neu und entfernt ihre Daten. `keep` macht die geltenden Werte zu manuellen.
    pub async fn delete_integration(&self, id: i64, keep: bool) -> Result<()> {
        let _w = self.writer.lock().await;
        let mut tx = self.pool().await.begin().await?;
        let row = sqlx::query("SELECT name, kind FROM integration WHERE id = ?").bind(id).fetch_optional(&mut *tx).await?.ok_or(Error::NotFound)?;
        let (name, kind): (String, String) = (row.get(0), row.get(1));
        let linked: Vec<i64> = sqlx::query_scalar("SELECT DISTINCT entity_id FROM source_record WHERE integration_id = ? AND entity_id IS NOT NULL").bind(id).fetch_all(&mut *tx).await?;
        for &e in &linked {
            if keep {
                adopt(&mut tx, e, id).await?;
            } else if is_auto(&mut tx, e).await? {
                let others: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM source_record WHERE entity_id = ? AND integration_id <> ?").bind(e).bind(id).fetch_one(&mut *tx).await?;
                if others == 0 {
                    sqlx::query("DELETE FROM field_override WHERE field = 'host' AND value = ?").bind(e.to_string()).execute(&mut *tx).await?;
                    sqlx::query("DELETE FROM entity WHERE id = ?").bind(e).execute(&mut *tx).await?;
                }
            }
        }
        crate::jobs::release(&mut tx, id, keep).await?;
        sqlx::query("DELETE FROM integration WHERE id = ?").bind(id).execute(&mut *tx).await?;
        for &e in &linked {
            if sqlx::query_scalar::<_, i64>("SELECT id FROM entity WHERE id = ?").bind(e).fetch_optional(&mut *tx).await?.is_some() {
                rebuild(&mut tx, e, None, now()).await?;
            }
        }
        note_from(&mut tx, "manual", Note { entity: None, subject: &name, kind: "integration", field: None, old: Some(&kind), new: None, op: None }).await?;
        tx.commit().await?;
        self.touched();
        Ok(())
    }
}

struct Sync {
    tx: Tx,
    integration: i64,
    source: String,
    options: Value,
    at: i64,
    counts: Counts,
    /// Einträge, die neu zu berechnen sind.
    dirty: BTreeSet<i64>,
    /// In diesem Lauf entstanden oder neu verbunden: kein Vergleich mit vorher.
    fresh: BTreeSet<i64>,
    /// Unverändert wieder gesehen, Zeitstempel fällig.
    due: Vec<i64>,
    /// Ein Datensatz fehlt erstmals oder ist nach einem Fehlen zurück: Beobachtungen sind anders aktuell als vorher.
    stale: bool,
}

impl Sync {
    async fn rows(&mut self) -> Result<Vec<Row_>> {
        let rows = sqlx::query("SELECT id, record_type, external_key, attrs_hash, present, missed, entity_id, link_level, last_seen FROM source_record WHERE integration_id = ?").bind(self.integration).fetch_all(&mut *self.tx).await?;
        Ok(rows
            .iter()
            .map(|r| Row_ { id: r.get(0), kind: r.get(1), key: r.get(2), hash: r.get(3), present: r.get(4), missed: r.get(5), entity: r.get(6), level: r.get(7), last_seen: r.get(8) })
            .collect())
    }

    async fn upsert(&mut self, r: &Record, old: Option<Row_>) -> Result<()> {
        let attrs = serde_json::to_string(r)?;
        let hash = Sha256::digest(attrs.as_bytes()).to_vec();
        match old {
            None => {
                sqlx::query("INSERT INTO source_record (source, integration_id, record_type, external_key, attrs, attrs_hash, first_seen, last_seen) VALUES (?,?,?,?,?,?,?,?)")
                    .bind(&self.source)
                    .bind(self.integration)
                    .bind(&r.kind)
                    .bind(&r.key)
                    .bind(attrs)
                    .bind(hash)
                    .bind(self.at)
                    .bind(self.at)
                    .execute(&mut *self.tx)
                    .await?;
            }
            Some(o) if o.hash != hash || !o.present => {
                sqlx::query("UPDATE source_record SET attrs = ?, attrs_hash = ?, present = 1, missed = 0, gone_at = NULL, last_seen = ? WHERE id = ?").bind(attrs).bind(hash).bind(self.at).bind(o.id).execute(&mut *self.tx).await?;
                if let Some(e) = o.entity {
                    self.dirty.insert(e);
                    if !o.present {
                        self.unarchive(e).await?;
                    }
                }
                self.counts.changed += 1;
            }
            Some(o) if o.missed > 0 => {
                sqlx::query("UPDATE source_record SET missed = 0, last_seen = ? WHERE id = ?").bind(self.at).bind(o.id).execute(&mut *self.tx).await?;
                self.due.push(o.id);
                if let Some(e) = o.entity {
                    self.dirty.insert(e);
                    self.stale = true;
                }
            }
            Some(o) if o.last_seen <= self.at - FLUSH_MS => self.due.push(o.id),
            Some(_) => {}
        }
        Ok(())
    }

    /// Wieder da: was der Abgleich archiviert hat, holt er auch zurück.
    async fn unarchive(&mut self, e: i64) -> Result<()> {
        let n = sqlx::query("UPDATE entity SET archived_at = NULL, archived_by = NULL WHERE id = ? AND archived_by = 'sync'").bind(e).execute(&mut *self.tx).await?.rows_affected();
        if n > 0 {
            self.log(e, "restored", None, None).await?;
        }
        Ok(())
    }

    async fn log(&mut self, e: i64, kind: &str, old: Option<&str>, new: Option<&str>) -> Result<()> {
        let name = name_of(&mut self.tx, e).await?;
        let src = self.source.clone();
        note_from(&mut self.tx, &src, Note { entity: Some(e), subject: &name, kind, field: None, old, new, op: None }).await
    }

    async fn miss(&mut self, r: Row_) -> Result<()> {
        let missed = r.missed + 1;
        let gone = missed >= patience(&r.kind);
        sqlx::query("UPDATE source_record SET missed = ?, present = ?, gone_at = CASE WHEN ? THEN COALESCE(gone_at, ?) END WHERE id = ?").bind(missed).bind(!gone).bind(gone).bind(self.at).bind(r.id).execute(&mut *self.tx).await?;
        if !gone {
            if r.missed == 0
                && let Some(e) = r.entity
            {
                self.dirty.insert(e);
                self.stale = true;
            }
            return Ok(());
        }
        self.counts.gone += 1;
        // Vorschläge zu etwas, das es nicht mehr gibt, sind gegenstandslos.
        sqlx::query("DELETE FROM match_case WHERE record_id = ? AND state = 'open'").bind(r.id).execute(&mut *self.tx).await?;
        let Some(e) = r.entity else { return Ok(()) };
        self.dirty.insert(e);
        let archive = r.kind == "container" && self.options["archive"].as_bool() != Some(false);
        if archive {
            let others: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM source_record WHERE entity_id = ? AND present = 1 AND id <> ?").bind(e).bind(r.id).fetch_one(&mut *self.tx).await?;
            if others == 0 && sqlx::query("UPDATE entity SET archived_at = ?, archived_by = 'sync' WHERE id = ? AND archived_at IS NULL").bind(self.at).bind(e).execute(&mut *self.tx).await?.rows_affected() > 0 {
                self.log(e, "archived", None, None).await?;
            }
        }
        Ok(())
    }

    async fn networks(&mut self, list: &[ObsNetwork]) -> Result<()> {
        for n in list {
            let rows = sqlx::query("SELECT id, name, vlan, gateway FROM network WHERE cidr = ?").bind(n.cidr.to_string()).fetch_all(&mut *self.tx).await?;
            let gateway = n.gateway.map(|g| g.to_string());
            let src = self.source.clone();
            let id: i64 = match rows.as_slice() {
                [] => {
                    let id = sqlx::query_scalar("INSERT INTO network (cidr, vlan, name, gateway, origin) VALUES (?,?,?,?,?) RETURNING id").bind(n.cidr.to_string()).bind(n.vlan).bind(&n.name).bind(&gateway).bind(&src).fetch_one(&mut *self.tx).await?;
                    let show = format!("{}, {}", n.name, n.cidr);
                    note_from(&mut self.tx, &src, Note { entity: None, subject: &n.name, kind: "network", field: None, old: None, new: Some(&show), op: None }).await?;
                    self.counts.networks += 1;
                    id
                }
                // Nur Lücken füllen, Vorhandenes gilt.
                [r] => {
                    let (id, name): (i64, String) = (r.get(0), r.get(1));
                    let pairs = [("vlan", r.get::<Option<i64>, _>(2).map(|v| v.to_string()), n.vlan.map(|v| v.to_string())), ("gateway", r.get(3), gateway)];
                    for (f, old, new) in pairs {
                        if let (None, Some(new)) = (old, new) {
                            let q = if f == "vlan" { "UPDATE network SET vlan = CAST(? AS INTEGER) WHERE id = ?" } else { "UPDATE network SET gateway = ? WHERE id = ?" };
                            sqlx::query(q).bind(&new).bind(id).execute(&mut *self.tx).await?;
                            note_from(&mut self.tx, &src, Note { entity: None, subject: &name, kind: "network", field: Some(f), old: None, new: Some(&new), op: None }).await?;
                            self.counts.networks += 1;
                        }
                    }
                    id
                }
                // Mehrere Umgebungen: nicht entscheidbar.
                _ => continue,
            };
            if let Some((from, to)) = n.dhcp {
                let have: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM ip_range WHERE network_id = ? AND type = 'dhcp'").bind(id).fetch_one(&mut *self.tx).await?;
                if have == 0 && n.cidr.contains(from) && n.cidr.contains(to) && ip::order(from) <= ip::order(to) {
                    sqlx::query("INSERT INTO ip_range (network_id, ip_from, ip_to, type, origin, color) VALUES (?,?,?,'dhcp',?,0)").bind(id).bind(ip::to_bytes(from).to_vec()).bind(ip::to_bytes(to).to_vec()).bind(&src).execute(&mut *self.tx).await?;
                    let show = format!("{from} bis {to}");
                    note_from(&mut self.tx, &src, Note { entity: None, subject: &n.name, kind: "network", field: Some("dhcp"), old: None, new: Some(&show), op: None }).await?;
                    self.counts.networks += 1;
                }
            }
        }
        if self.counts.networks > 0 {
            network::relocate(&mut self.tx).await?;
        }
        Ok(())
    }

    async fn separate(&mut self, record: i64) -> Result<HashSet<i64>> {
        Ok(sqlx::query_scalar("SELECT entity_id FROM match_case WHERE record_id = ? AND state = 'separate'").bind(record).fetch_all(&mut *self.tx).await?.into_iter().collect())
    }

    /// Ordnet neue Datensätze zu und versucht es bei eigenständigen erneut.
    async fn link(&mut self) -> Result<()> {
        let inv = load::inventory(&mut self.tx).await?;
        // Host zuerst, alles andere hängt daran.
        let order = |k: &str| nodus_core::RECORD_TYPES.iter().position(|t| *t == k).unwrap_or(9);
        let mut rows = self.rows().await?;
        rows.retain(|r| r.present && (r.entity.is_none() || r.level.as_deref() == Some("new")));
        rows.sort_by_key(|r| (order(&r.kind), r.id));
        let hosts: Vec<(String, Option<i64>)> = sqlx::query("SELECT external_key, entity_id FROM source_record WHERE integration_id = ? AND record_type = 'host'").bind(self.integration).fetch_all(&mut *self.tx).await?.iter().map(|r| (r.get(0), r.get(1))).collect();
        let mut hosts: HashMap<String, Option<i64>> = hosts.into_iter().collect();
        for r in rows {
            let attrs: String = sqlx::query_scalar("SELECT attrs FROM source_record WHERE id = ?").bind(r.id).fetch_one(&mut *self.tx).await?;
            let mut rec: Record = serde_json::from_str(&attrs)?;
            rec.kind = r.kind.clone();
            rec.key = r.key.clone();
            let own = match r.entity {
                Some(e) if is_auto(&mut self.tx, e).await? => Some(e),
                // Von Hand ergänzt: bleibt ein eigener Eintrag.
                Some(_) => {
                    self.set_link(r.id, r.entity, "kept", None).await?;
                    sqlx::query("DELETE FROM match_case WHERE record_id = ? AND state = 'open'").bind(r.id).execute(&mut *self.tx).await?;
                    continue;
                }
                None => None,
            };
            let taken: Vec<i64> = sqlx::query_scalar("SELECT entity_id FROM source_record WHERE integration_id = ?1 AND record_type = ?2 AND (present = 1 OR ?2 = 'client') AND id <> ?3 AND entity_id IS NOT NULL").bind(self.integration).bind(&r.kind).bind(r.id).fetch_all(&mut *self.tx).await?;
            let ctx = Context {
                host: rec.host.as_ref().and_then(|h| hosts.get(h).copied().flatten()),
                chosen: if r.kind == "host" { self.options["host"].as_i64() } else { None },
                separate: self.separate(r.id).await?,
                taken: taken.into_iter().collect(),
                own,
            };
            let entity = match decide(&inv, &rec, &ctx) {
                Decision::Link(m) => self.join(&r, own, &m).await?,
                Decision::Ask(list) => {
                    let e = self.stand_alone(&r, own).await?;
                    self.ask(r.id, &list).await?;
                    e
                }
                Decision::Nothing => {
                    let e = self.stand_alone(&r, own).await?;
                    self.ask(r.id, &[]).await?;
                    e
                }
            };
            if r.kind == "host" {
                hosts.insert(r.key.clone(), Some(entity));
            }
        }
        Ok(())
    }

    async fn set_link(&mut self, record: i64, entity: Option<i64>, level: &str, reason: Option<&str>) -> Result<()> {
        sqlx::query("UPDATE source_record SET entity_id = ?, link_level = ?, link_reason = ? WHERE id = ?").bind(entity).bind(level).bind(reason).bind(record).execute(&mut *self.tx).await?;
        Ok(())
    }

    async fn join(&mut self, r: &Row_, own: Option<i64>, m: &Match) -> Result<i64> {
        let why = m.reasons.join(", ");
        self.set_link(r.id, Some(m.entity), m.level.id(), Some(&why)).await?;
        sqlx::query("DELETE FROM match_case WHERE record_id = ? AND state = 'open'").bind(r.id).execute(&mut *self.tx).await?;
        self.counts.linked += 1;
        self.dirty.insert(m.entity);
        self.fresh.insert(m.entity);
        self.unarchive(m.entity).await?;
        let src = self.source.clone();
        let name = name_of(&mut self.tx, m.entity).await?;
        note_from(&mut self.tx, &src, Note { entity: Some(m.entity), subject: &name, kind: "linked", field: None, old: None, new: Some(&why), op: None }).await?;
        if let Some(o) = own {
            self.absorb(o, m.entity).await?;
        }
        Ok(m.entity)
    }

    /// Ein Eintrag, der nur aus Beobachtung bestand, geht in einem anderen auf.
    async fn absorb(&mut self, from: i64, into: i64) -> Result<()> {
        let kids: Vec<i64> = sqlx::query_scalar("SELECT id FROM entity WHERE host_id = ?").bind(from).fetch_all(&mut *self.tx).await?;
        sqlx::query("UPDATE field_override SET value = ? WHERE field = 'host' AND value = ?").bind(into.to_string()).bind(from.to_string()).execute(&mut *self.tx).await?;
        // Kein Eintrag läuft auf sich selbst.
        sqlx::query("DELETE FROM field_override WHERE entity_id = ? AND field = 'host' AND value = ?").bind(into).bind(into.to_string()).execute(&mut *self.tx).await?;
        sqlx::query("UPDATE interface SET uplink_entity_id = CASE WHEN entity_id = ?1 THEN NULL ELSE ?1 END WHERE uplink_entity_id = ?2").bind(into).bind(from).execute(&mut *self.tx).await?;
        sqlx::query("UPDATE change SET entity_id = ? WHERE entity_id = ?").bind(into).bind(from).execute(&mut *self.tx).await?;
        sqlx::query("DELETE FROM entity WHERE id = ?").bind(from).execute(&mut *self.tx).await?;
        self.dirty.remove(&from);
        self.fresh.remove(&from);
        self.dirty.extend(kids.into_iter().filter(|k| *k != into));
        Ok(())
    }

    async fn stand_alone(&mut self, r: &Row_, own: Option<i64>) -> Result<i64> {
        if let Some(e) = own {
            return Ok(e);
        }
        let e: i64 = sqlx::query_scalar("INSERT INTO entity (created_at) VALUES (?) RETURNING id").bind(self.at).fetch_one(&mut *self.tx).await?;
        self.set_link(r.id, Some(e), "new", None).await?;
        self.counts.created += 1;
        self.dirty.insert(e);
        self.fresh.insert(e);
        Ok(e)
    }

    async fn ask(&mut self, record: i64, list: &[Match]) -> Result<()> {
        let open: Vec<i64> = sqlx::query_scalar("SELECT entity_id FROM match_case WHERE record_id = ? AND state = 'open'").bind(record).fetch_all(&mut *self.tx).await?;
        for gone in open.iter().filter(|e| !list.iter().any(|m| m.entity == **e)) {
            sqlx::query("DELETE FROM match_case WHERE record_id = ? AND entity_id = ? AND state = 'open'").bind(record).bind(gone).execute(&mut *self.tx).await?;
        }
        for m in list {
            let n = sqlx::query("INSERT INTO match_case (record_id, entity_id, reasons, against, created_at) VALUES (?,?,?,?,?) ON CONFLICT (record_id, entity_id) DO UPDATE SET reasons = excluded.reasons, against = excluded.against WHERE state = 'open'")
                .bind(record)
                .bind(m.entity)
                .bind(serde_json::to_string(&m.reasons)?)
                .bind(serde_json::to_string(&m.against)?)
                .bind(self.at)
                .execute(&mut *self.tx)
                .await?
                .rows_affected();
            if n > 0 && !open.contains(&m.entity) {
                self.counts.cases += 1;
            }
        }
        if open.len() != list.len()
            && let Some(e) = sqlx::query_scalar::<_, Option<i64>>("SELECT entity_id FROM source_record WHERE id = ?").bind(record).fetch_one(&mut *self.tx).await?
        {
            self.dirty.insert(e);
        }
        Ok(())
    }

    /// Betroffene Einträge neu berechnen, Hosts vor ihren Gästen.
    async fn settle(&mut self) -> Result<()> {
        let mut all: Vec<i64> = self.dirty.iter().copied().collect();
        let mut rank = HashMap::new();
        for &e in &all {
            let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM source_record WHERE entity_id = ? AND record_type IN ('host','device')").bind(e).fetch_one(&mut *self.tx).await?;
            rank.insert(e, n == 0);
        }
        all.sort_by_key(|e| (rank[e], *e));
        for e in all {
            let src = self.source.clone();
            let quiet = self.fresh.contains(&e);
            rebuild(&mut self.tx, e, (!quiet).then_some(src.as_str()), self.at).await?;
            if quiet {
                let level: Option<String> = sqlx::query_scalar("SELECT link_level FROM source_record WHERE entity_id = ? AND first_seen = ? LIMIT 1").bind(e).bind(self.at).fetch_optional(&mut *self.tx).await?.flatten();
                if level.as_deref() == Some("new") {
                    self.log(e, "created", None, None).await?;
                }
            }
        }
        // Hosts nach ihren Gästen noch einmal: Welche Adressen ihren Gästen gehören, kann sich geändert haben.
        let hosts: Vec<i64> = sqlx::query_scalar("SELECT DISTINCT host_id FROM entity WHERE host_id IS NOT NULL AND id IN (SELECT value FROM json_each(?))").bind(serde_json::to_string(&self.dirty)?).fetch_all(&mut *self.tx).await?;
        for h in hosts {
            rebuild(&mut self.tx, h, None, self.at).await?;
        }
        Ok(())
    }

    /// Zeitstempel gesammelt schreiben statt bei jedem Lauf, und nur für Datensätze, die dieser Lauf tatsächlich gesehen hat.
    /// Eine Adresse frischt nur der Datensatz auf, der sie meldet: Was eine andere Quelle zuletzt sah, bleibt so alt, wie es ist.
    async fn flush(&mut self) -> Result<bool> {
        if self.due.is_empty() {
            return Ok(false);
        }
        let records = serde_json::to_string(&self.due)?;
        sqlx::query("UPDATE source_record SET last_seen = ?1 WHERE id IN (SELECT value FROM json_each(?2))").bind(self.at).bind(&records).execute(&mut *self.tx).await?;
        // Verbindung erst jetzt lesen: Dieser Lauf kann Datensätze umgehängt haben.
        sqlx::query("UPDATE entity SET last_seen = ?1 WHERE id IN (SELECT entity_id FROM source_record WHERE id IN (SELECT value FROM json_each(?2)))").bind(self.at).bind(&records).execute(&mut *self.tx).await?;
        // Je Datensatz die Adressen, die er meldet: Eintrag, MAC und Adresse. Meldet eine zweite Quelle dieselbe Adresse, frischt auch sie die gemeinsame Zeile auf.
        let mut seen = vec![];
        for r in sqlx::query("SELECT attrs, entity_id FROM source_record WHERE entity_id IS NOT NULL AND id IN (SELECT value FROM json_each(?1))").bind(&records).fetch_all(&mut *self.tx).await? {
            let Ok(rec) = serde_json::from_str::<Record>(r.get(0)) else { continue };
            let e: i64 = r.get(1);
            for i in &rec.interfaces {
                for a in i.addresses.iter().filter(|a| a.observed) {
                    if let Ok(ip) = ip::parse_ip(&a.ip) {
                        seen.push(serde_json::json!({"e": e, "m": i.mac, "ip": hex(&ip::to_bytes(ip))}));
                    }
                }
            }
        }
        sqlx::query(
            "UPDATE address SET last_seen = ?1 WHERE state = 'observed' AND id IN (SELECT a.id FROM json_each(?2) j JOIN interface i ON i.entity_id = json_extract(j.value, '$.e') AND i.origin = 'sync' AND i.mac IS json_extract(j.value, '$.m') \
             JOIN address a ON a.interface_id = i.id AND hex(a.ip) = json_extract(j.value, '$.ip'))",
        )
        .bind(self.at)
        .bind(serde_json::to_string(&seen)?)
        .execute(&mut *self.tx)
        .await?;
        Ok(true)
    }

    /// Unraid und Docker wissen, welche MAC ihr Container oder ihre VM gerade hat. Ein Client mit dieser MAC gehört zum selben Eintrag,
    /// gleich in welcher Reihenfolge die Quellen abgleichen und wohin er vorher verbunden war. Von Hand Verbundenes und Getrenntes bleibt.
    async fn owners(&mut self) -> Result<()> {
        let mut owner: HashMap<String, Option<i64>> = HashMap::new();
        for r in sqlx::query("SELECT s.attrs, s.entity_id FROM source_record s JOIN entity e ON e.id = s.entity_id WHERE s.record_type IN ('container','vm') AND s.present = 1 AND s.integration_id IN (SELECT id FROM integration WHERE enabled = 1) AND s.missed = 0 AND (e.archived_at IS NULL OR e.archived_by = 'sync')").fetch_all(&mut *self.tx).await? {
            let Ok(rec) = serde_json::from_str::<Record>(r.get(0)) else { continue };
            // Nur was gerade läuft, hat seine MAC sicher.
            if rec.state != "online" {
                continue;
            }
            let e: i64 = r.get(1);
            for m in rec.macs() {
                // Dieselbe MAC an mehreren Gästen, etwa bei ipvlan: kein Beweis.
                owner.entry(m.to_string()).and_modify(|o| if *o != Some(e) { *o = None }).or_insert(Some(e));
            }
        }
        // Die MAC eines Hosts oder Netzwerkgeräts gehört nie einem Gast, auch wenn ein ipvlan-Container sie meldet.
        for r in sqlx::query_scalar::<_, String>("SELECT s.attrs FROM source_record s WHERE s.record_type IN ('host','device') AND s.present = 1 AND s.integration_id IN (SELECT id FROM integration WHERE enabled = 1)").fetch_all(&mut *self.tx).await? {
            if let Ok(rec) = serde_json::from_str::<Record>(&r) {
                for m in rec.macs() {
                    owner.remove(m);
                }
            }
        }
        if owner.is_empty() {
            return Ok(());
        }
        let clients = sqlx::query("SELECT s.id, s.attrs, s.entity_id, s.source FROM source_record s WHERE s.record_type = 'client' AND s.present = 1 AND s.integration_id IN (SELECT id FROM integration WHERE enabled = 1) AND s.missed = 0 AND s.entity_id IS NOT NULL AND COALESCE(s.link_level, '') NOT IN ('manual','kept')").fetch_all(&mut *self.tx).await?;
        for r in clients {
            let (id, e, source): (i64, i64, String) = (r.get(0), r.get(2), r.get(3));
            let Ok(rec) = serde_json::from_str::<Record>(r.get(1)) else { continue };
            // Gehört eine seiner MACs schon diesem Eintrag, bleibt er: kein Hin und Her.
            if rec.macs().any(|m| owner.get(m) == Some(&Some(e))) {
                continue;
            }
            let Some((m, to)) = rec.macs().find_map(|m| owner.get(m).copied().flatten().map(|o| (m.to_string(), o))) else { continue };
            // Von Hand dort dokumentiert oder getrennt: die Person entscheidet, „Prüfen" zeigt den doppelten Eintrag.
            let documented: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM interface WHERE entity_id = ? AND origin = 'manual' AND mac = ?").bind(e).bind(&m).fetch_one(&mut *self.tx).await?;
            if documented > 0 || self.separate(id).await?.contains(&to) {
                continue;
            }
            let why = format!("MAC {m} gehört laut {} zu diesem Eintrag", nodus_core::source_name(&source_of_guest(&mut self.tx, to).await?));
            self.set_link(id, Some(to), "certain", Some(&why)).await?;
            sqlx::query("DELETE FROM match_case WHERE record_id = ? AND state = 'open'").bind(id).execute(&mut *self.tx).await?;
            self.counts.linked += 1;
            self.dirty.extend([e, to]);
            self.unarchive(to).await?;
            let name = name_of(&mut self.tx, to).await?;
            note_from(&mut self.tx, &source, Note { entity: Some(to), subject: &name, kind: "linked", field: None, old: None, new: Some(&why), op: None }).await?;
            let rest: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM source_record WHERE entity_id = ?").bind(e).fetch_one(&mut *self.tx).await?;
            if rest == 0 && is_auto(&mut self.tx, e).await? {
                self.absorb(e, to).await?;
            }
        }
        Ok(())
    }
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02X}")).collect()
}

/// Quelle, die den Gast meldet.
async fn source_of_guest(tx: &mut Tx, e: i64) -> Result<String> {
    Ok(sqlx::query_scalar("SELECT source FROM source_record WHERE entity_id = ? AND record_type IN ('container','vm') AND present = 1 LIMIT 1").bind(e).fetch_optional(&mut **tx).await?.unwrap_or_default())
}

/// Einmal nach einem Update: berechnete Schnittstellen und Adressen aller Einträge neu aufbauen und Clients ihren Gästen zuordnen.
/// Wiederholbar, Manuelles bleibt unberührt, der Verlauf erhält keine Einträge für die Neuberechnung. Vorher sichert `Store::open` die Datenbank.
pub(crate) async fn reconcile(pool: &SqlitePool) -> Result<()> {
    let done: Option<String> = sqlx::query_scalar("SELECT value FROM setting WHERE key = 'derived'").fetch_optional(pool).await?;
    if done.as_deref() == Some(DERIVED) {
        return Ok(());
    }
    let tx = pool.begin().await?;
    let mut s = Sync { tx, integration: 0, source: String::new(), options: Value::Null, at: now(), counts: Counts::default(), dirty: BTreeSet::new(), fresh: BTreeSet::new(), due: vec![], stale: false };
    s.owners().await?;
    let all: Vec<i64> = sqlx::query_scalar("SELECT DISTINCT entity_id FROM source_record WHERE entity_id IS NOT NULL").fetch_all(&mut *s.tx).await?;
    s.dirty.extend(all);
    let mut list: Vec<i64> = s.dirty.iter().copied().collect();
    let mut guest = HashMap::new();
    for &e in &list {
        let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM source_record WHERE entity_id = ? AND record_type IN ('host','device')").bind(e).fetch_one(&mut *s.tx).await?;
        guest.insert(e, n == 0);
    }
    list.sort_by_key(|e| (guest[e], *e));
    // Zweimal: Im ersten Durchgang sehen Hosts noch die alten Zeilen ihrer Gäste.
    for e in list.iter().chain(&list) {
        if sqlx::query_scalar::<_, i64>("SELECT id FROM entity WHERE id = ?").bind(e).fetch_optional(&mut *s.tx).await?.is_some() {
            rebuild(&mut s.tx, *e, None, s.at).await?;
        }
    }
    sqlx::query("INSERT INTO setting (key, value) VALUES ('derived', ?) ON CONFLICT (key) DO UPDATE SET value = excluded.value").bind(DERIVED).execute(&mut *s.tx).await?;
    s.tx.commit().await?;
    tracing::info!(entries = list.len(), moved = s.counts.linked, "Beobachtungen neu berechnet");
    Ok(())
}

/// Offener Vorschlag: gehört dieser Datensatz zu jenem Eintrag?
#[derive(Serialize, Debug)]
pub struct Case {
    pub id: i64,
    pub source: String,
    pub integration: String,
    pub record_type: String,
    pub record_name: String,
    pub record_entity: Option<i64>,
    /// MAC und Adressen des Datensatzes zum Vergleichen.
    pub macs: Vec<String>,
    pub ips: Vec<String>,
    pub entity: i64,
    pub entity_name: String,
    pub reasons: Vec<String>,
    pub against: Vec<String>,
    pub created_at: i64,
}

impl Store {
    pub async fn open_cases(&self) -> Result<Vec<Case>> {
        let rows = sqlx::query(
            "SELECT m.id, s.source, i.name, s.record_type, s.attrs, s.entity_id, m.entity_id, e.name, m.reasons, m.against, m.created_at FROM match_case m JOIN source_record s ON s.id = m.record_id \
             JOIN integration i ON i.id = s.integration_id JOIN entity e ON e.id = m.entity_id WHERE m.state = 'open' AND s.present = 1 AND e.merged_into IS NULL AND e.archived_at IS NULL ORDER BY m.record_id, m.id",
        )
        .fetch_all(&self.pool().await)
        .await?;
        Ok(rows
            .iter()
            .map(|r| {
                let rec: Record = serde_json::from_str(r.get(4)).unwrap_or_default();
                Case {
                    id: r.get(0),
                    source: r.get(1),
                    integration: r.get(2),
                    record_type: r.get(3),
                    record_name: rec.label(),
                    record_entity: r.get(5),
                    macs: rec.macs().map(Into::into).collect(),
                    ips: rec.lan_ips().map(|i| i.to_string()).collect(),
                    entity: r.get(6),
                    entity_name: r.get(7),
                    reasons: serde_json::from_str(r.get(8)).unwrap_or_default(),
                    against: serde_json::from_str(r.get(9)).unwrap_or_default(),
                    created_at: r.get(10),
                }
            })
            .collect())
    }
}

/// Ohne jede Angabe von Hand: entstanden aus Beobachtung und jederzeit neu zuordenbar.
/// Ohne eigene Angaben, nicht von Hand archiviert und auf keiner Seite verlinkt.
async fn disposable(tx: &mut Tx, e: i64, linked: &HashSet<i64>) -> Result<bool> {
    let archived: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM entity WHERE id = ? AND archived_at IS NOT NULL AND COALESCE(archived_by, '') <> 'sync'").bind(e).fetch_one(&mut **tx).await?;
    Ok(archived == 0 && !linked.contains(&e) && is_auto(tx, e).await?)
}

pub(crate) async fn is_auto(tx: &mut Tx, e: i64) -> Result<bool> {
    let n: i64 = sqlx::query_scalar(
        "SELECT (SELECT COUNT(*) FROM field_override WHERE entity_id = ?1) + (SELECT COUNT(*) FROM interface WHERE entity_id = ?1 AND origin = 'manual') + (SELECT COUNT(*) FROM entity_tag WHERE entity_id = ?1) \
         + (SELECT COUNT(*) FROM custom_value WHERE entity_id = ?1) + (SELECT COUNT(*) FROM entity WHERE merged_into = ?1) + (SELECT COUNT(*) FROM source_record WHERE entity_id = ?1 AND link_level IN ('manual','kept')) \
         + (SELECT COUNT(*) FROM backup_job_entity WHERE entity_id = ?1) + (SELECT COUNT(*) FROM match_case WHERE entity_id = ?1 AND state = 'separate')",
    )
    .bind(e)
    .fetch_one(&mut **tx)
    .await?;
    Ok(n == 0)
}

#[derive(Default, PartialEq)]
struct View {
    name: String,
    fields: Vec<(&'static str, Option<String>)>,
}

/// Was in den Verlauf gehört, wenn es sich durch eine Quelle ändert.
async fn view(tx: &mut Tx, e: i64) -> Result<View> {
    let r = sqlx::query("SELECT e.name, e.kind, e.hostname, e.image, h.name, e.status, e.archived_at FROM entity e LEFT JOIN entity h ON h.id = e.host_id WHERE e.id = ?").bind(e).fetch_one(&mut **tx).await?;
    let kind: String = r.get(1);
    let status: String = r.get(5);
    let mut ips = vec![];
    for a in sqlx::query("SELECT a.ip FROM address a JOIN interface i ON i.id = a.interface_id WHERE i.entity_id = ? AND i.origin = 'sync' AND a.scope = 'lan'").bind(e).fetch_all(&mut **tx).await? {
        ips.extend(ip::from_bytes(a.get(0)));
    }
    ips.sort_by_key(|i| ip::order(*i));
    ips.dedup();
    let macs: Vec<String> = sqlx::query_scalar("SELECT DISTINCT mac FROM interface WHERE entity_id = ? AND origin = 'sync' AND mac IS NOT NULL ORDER BY mac").bind(e).fetch_all(&mut **tx).await?;
    let list = |v: Vec<String>| (!v.is_empty()).then(|| v.join(", "));
    // Kommen und Gehen von Clients bleibt draußen.
    let watched = matches!(kind.as_str(), "server" | "vm" | "container" | "gateway" | "switch" | "ap");
    let shown = nodus_core::Entity { kind: kind.clone(), status: status.clone(), ..Default::default() }.status_name().to_string();
    Ok(View {
        name: r.get(0),
        fields: vec![
            ("name", Some(r.get(0))),
            ("kind", Some(nodus_core::kind_name(&kind).into())),
            ("hostname", r.get(2)),
            ("image", r.get(3)),
            ("host", r.get(4)),
            ("status", (watched && status != "documented" && status != "unclear").then_some(shown)),
            ("ip", list(ips.iter().map(ToString::to_string).collect())),
            ("mac", list(macs)),
        ],
    })
}

/// Berechnet Werte, Schnittstellen und Zustand eines Eintrags aus seinen Datensätzen. Manuelles bleibt unberührt.
pub(crate) async fn rebuild(tx: &mut Tx, e: i64, log: Option<&str>, at: i64) -> Result<()> {
    let before = view(tx, e).await?;
    resolve_entity(tx, e).await?;
    let rows = sqlx::query("SELECT integration_id, record_type, attrs, present, first_seen, last_seen, id, link_level, missed FROM source_record WHERE entity_id = ? ORDER BY present DESC, CASE source WHEN 'unraid' THEN 0 WHEN 'docker' THEN 1 ELSE 2 END, id").bind(e).fetch_all(&mut **tx).await?;
    let nets = network::list(tx).await?;

    let mut first: HashMap<IpAddr, i64> = HashMap::new();
    for r in sqlx::query("SELECT a.ip, a.first_seen FROM address a JOIN interface i ON i.id = a.interface_id WHERE i.entity_id = ? AND i.origin = 'sync' AND a.first_seen IS NOT NULL").bind(e).fetch_all(&mut **tx).await? {
        if let Some(ip) = ip::from_bytes(r.get(0)) {
            first.insert(ip, r.get(1));
        }
    }
    sqlx::query("DELETE FROM interface WHERE entity_id = ? AND origin = 'sync'").bind(e).execute(&mut **tx).await?;
    // Adressen der eigenen Container: UniFi meldet sie bei ipvlan unter der MAC des Hosts.
    let mut guests = HashSet::new();
    for r in sqlx::query("SELECT a.ip FROM address a JOIN interface i ON i.id = a.interface_id JOIN entity x ON x.id = i.entity_id WHERE x.host_id = ? AND a.scope = 'lan' AND a.state <> 'historical'").bind(e).fetch_all(&mut **tx).await? {
        guests.extend(ip::from_bytes(r.get(0)));
    }

    // Je Schnittstelle: Kennung, MAC und ihre Adressen mit Zeile und Rang des Zustands.
    type Rows = HashMap<IpAddr, (i64, u8, Option<i64>)>;
    let mut made: Vec<(i64, Option<String>, Rows)> = vec![];
    let mut states: Vec<(String, String, bool)> = vec![];
    let (mut first_seen, mut last_seen): (Option<i64>, Option<i64>) = (None, None);
    let mut open = false;
    for (pos, r) in rows.iter().enumerate() {
        let (integration, kind, present): (i64, String, bool) = (r.get(0), r.get(1), r.get(3));
        let Ok(rec) = serde_json::from_str::<Record>(r.get(2)) else { continue };
        let (record, seen, since): (i64, i64, i64) = (r.get(6), r.get(5), r.get(4));
        // Im letzten vollständigen Lauf enthalten.
        let current = present && r.get::<i64, _>(8) == 0;
        first_seen = first_seen.into_iter().chain([since]).min();
        last_seen = last_seen.into_iter().chain([seen]).max();
        states.push((kind.clone(), rec.state.clone(), present));
        if r.get::<Option<&str>, _>(7) == Some("new") && present {
            open |= sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM match_case WHERE record_id = ? AND state = 'open'").bind(record).fetch_one(&mut **tx).await? > 0;
        }
        for i in &rec.interfaces {
            let uplink: Option<i64> = match &i.uplink_key {
                Some(k) => sqlx::query_scalar("SELECT entity_id FROM source_record WHERE integration_id = ? AND record_type = 'device' AND external_key = ?").bind(integration).bind(k).fetch_optional(&mut **tx).await?.flatten().filter(|u| *u != e),
                None => None,
            };
            let at_hand = made.iter().position(|m| m.1.is_some() && m.1 == i.mac);
            let iid = match at_hand {
                Some(n) => {
                    sqlx::query("UPDATE interface SET uplink_entity_id = COALESCE(uplink_entity_id, ?), present = MAX(present, ?) WHERE id = ?").bind(uplink).bind(current).bind(made[n].0).execute(&mut **tx).await?;
                    n
                }
                None => {
                    let id: i64 = sqlx::query_scalar("INSERT INTO interface (entity_id, position, name, mac, medium, uplink_entity_id, origin, present) VALUES (?,?,?,?,?,?,'sync',?) RETURNING id")
                        .bind(e)
                        .bind(1000 + pos as i64)
                        .bind(&i.name)
                        .bind(&i.mac)
                        .bind(if nodus_core::MEDIA.contains(&i.medium.as_str()) { i.medium.as_str() } else { "other" })
                        .bind(uplink)
                        .bind(current)
                        .fetch_one(&mut **tx)
                        .await?;
                    made.push((id, i.mac.clone(), HashMap::new()));
                    made.len() - 1
                }
            };
            for a in &i.addresses {
                let Ok(addr) = ip::parse_ip(&a.ip) else { continue };
                if kind == "client" && guests.contains(&addr) {
                    continue;
                }
                let net = if a.scope == "docker_internal" { None } else { locate(&nets, addr) };
                // Was ein verschwundener Datensatz meldete, ist nur noch zuletzt gesehen, auch eine feste Adresse.
                // Ein Datensatz, der im letzten Lauf fehlte, zählt weniger als einer, der darin stand; beim Laden gilt seine Adresse als zuletzt gesehen.
                let (st, rank) = match (present, a.observed) {
                    (false, _) => (state::HISTORICAL, 0),
                    (true, false) => (state::CONFIGURED, 1),
                    (true, true) => (state::OBSERVED, if current { 3 } else { 2 }),
                };
                let last = a.observed.then_some(seen);
                // Meldet ein zweiter Datensatz dieselbe Adresse an derselben Schnittstelle, gilt die stärkere Aussage, bei gleicher die jüngere.
                if let Some(&(row, had, when)) = made[iid].2.get(&addr) {
                    if rank > had || (rank == had && last > when) {
                        sqlx::query("UPDATE address SET state = ?, last_seen = ?, record_id = ? WHERE id = ?").bind(st).bind(last).bind(record).bind(row).execute(&mut **tx).await?;
                        made[iid].2.insert(addr, (row, rank, last));
                    }
                    continue;
                }
                let row: i64 = sqlx::query_scalar("INSERT INTO address (interface_id, network_id, ip, scope, assignment, state, first_seen, last_seen, record_id) VALUES (?,?,?,?,?,?,?,?,?) RETURNING id")
                    .bind(made[iid].0)
                    .bind(net)
                    .bind(ip::to_bytes(addr).to_vec())
                    .bind(&a.scope)
                    .bind(&a.assignment)
                    .bind(st)
                    .bind(first.get(&addr).copied().or(a.observed.then_some(if present { at } else { since })))
                    .bind(last)
                    .bind(record)
                    .fetch_one(&mut **tx)
                    .await?;
                made[iid].2.insert(addr, (row, rank, last));
            }
        }
    }
    let status = if open { "unclear" } else { status(&states) };
    sqlx::query("UPDATE entity SET status = ?, first_seen = ?, last_seen = ? WHERE id = ?").bind(status).bind(first_seen).bind(last_seen).bind(e).execute(&mut **tx).await?;
    // Ohne Namen hilft die MAC weiter.
    sqlx::query("UPDATE entity SET name = COALESCE((SELECT mac FROM interface WHERE entity_id = ?1 AND mac IS NOT NULL ORDER BY position, id LIMIT 1), 'Ohne Namen') WHERE id = ?1 AND name = ''").bind(e).execute(&mut **tx).await?;

    if let Some(source) = log {
        let after = view(tx, e).await?;
        for ((f, o), (_, n)) in before.fields.iter().zip(&after.fields) {
            if o != n && !(*f == "status" && (o.is_none() || n.is_none())) {
                note_from(tx, source, Note { entity: Some(e), subject: &after.name, kind: "changed", field: Some(f), old: o.as_deref(), new: n.as_deref(), op: None }).await?;
            }
        }
    }
    Ok(())
}

fn status(s: &[(String, String, bool)]) -> &'static str {
    if s.is_empty() {
        return "documented";
    }
    // Wer den Gast betreibt, weiß es am besten.
    let guest: Vec<_> = s.iter().filter(|x| matches!(x.0.as_str(), "container" | "vm")).collect();
    if let Some(g) = guest.iter().find(|g| g.2).or(guest.first()) {
        return if !g.2 {
            "unseen"
        } else if g.1 == "online" {
            "online"
        } else {
            "stopped"
        };
    }
    if s.iter().any(|x| x.2 && x.1 == "online" && x.0 != "disk") {
        "online"
    } else if s.iter().all(|x| x.0 == "disk") {
        if s.iter().any(|x| x.2) { "online" } else { "unseen" }
    } else {
        "offline"
    }
}

/// Macht die Werte einer Anbindung zu manuellen, damit sie ohne sie bestehen bleiben.
async fn adopt(tx: &mut Tx, e: i64, integration: i64) -> Result<()> {
    let r = sqlx::query("SELECT name, kind, hostname, host_id, vendor, model, os, url, image, netmode, ports FROM entity WHERE id = ?").bind(e).fetch_one(&mut **tx).await?;
    let mine: Vec<String> = sqlx::query_scalar("SELECT attrs FROM source_record WHERE entity_id = ? AND integration_id = ?").bind(e).bind(integration).fetch_all(&mut **tx).await?;
    let records: Vec<Record> = mine.iter().filter_map(|a| serde_json::from_str(a).ok()).collect();
    let host: Option<i64> = r.get(3);
    let has = |f: &str| records.iter().any(|x| x.fields.contains_key(f));
    let values = [
        ("name", Some(r.get::<String, _>(0)), true),
        ("kind", Some(r.get(1)).filter(|k: &String| k != "unknown"), has("kind")),
        ("hostname", r.get(2), has("hostname")),
        ("host", host.map(|h| h.to_string()), records.iter().any(|x| x.host.is_some())),
        ("vendor", r.get(4), has("vendor")),
        ("model", r.get(5), has("model")),
        ("os", r.get(6), has("os")),
        ("url", r.get(7), has("url")),
        ("image", r.get(8), has("image")),
        ("netmode", r.get(9), has("netmode")),
        ("ports", r.get(10), has("ports")),
    ];
    for (f, v, from_here) in values {
        if let (Some(v), true) = (v, from_here) {
            sqlx::query("INSERT OR IGNORE INTO field_override (entity_id, field, value, set_at) VALUES (?,?,?,?)").bind(e).bind(f).bind(v).bind(now()).execute(&mut **tx).await?;
        }
    }
    // Beobachtete Schnittstellen dieser Anbindung, die nirgends dokumentiert sind.
    let macs: Vec<String> = sqlx::query_scalar("SELECT mac FROM interface WHERE entity_id = ? AND origin = 'manual' AND mac IS NOT NULL").bind(e).fetch_all(&mut **tx).await?;
    let mut ips = HashSet::new();
    for r in sqlx::query("SELECT a.ip FROM address a JOIN interface i ON i.id = a.interface_id WHERE i.entity_id = ? AND i.origin = 'manual'").bind(e).fetch_all(&mut **tx).await? {
        ips.extend(ip::from_bytes(r.get(0)));
    }
    let nets: Vec<(Id, String, Cidr)> = network::list(tx).await?;
    for i in records.iter().flat_map(|r| &r.interfaces) {
        let fresh: Vec<IpAddr> = i.addresses.iter().filter(|a| a.scope == "lan").filter_map(|a| ip::parse_ip(&a.ip).ok()).filter(|a| !ips.contains(a)).collect();
        let known = i.mac.as_ref().is_some_and(|m| macs.contains(m));
        if known || (fresh.is_empty() && i.mac.is_none()) {
            continue;
        }
        let id: i64 = sqlx::query_scalar("INSERT INTO interface (entity_id, position, name, mac, medium, origin) VALUES (?, 900, ?, ?, ?, 'manual') RETURNING id").bind(e).bind(&i.name).bind(&i.mac).bind(if i.medium.is_empty() { "other" } else { &i.medium }).fetch_one(&mut **tx).await?;
        for a in fresh {
            sqlx::query("INSERT INTO address (interface_id, network_id, ip) VALUES (?,?,?)").bind(id).bind(locate(&nets, a)).bind(ip::to_bytes(a).to_vec()).execute(&mut **tx).await?;
            ips.insert(a);
        }
    }
    Ok(())
}
