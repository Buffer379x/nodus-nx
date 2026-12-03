//! Beobachtungen einer Quelle übernehmen. Ablauf und Regeln: docs/SYNCHRONIZATION.md.
use crate::{
    entity::{name_of, resolve_entity},
    history::{note_from, Note},
    load, network, now, Error, Result, Store, Tx,
};
use nodus_core::{
    ip, locate,
    matching::{decide, Context, Decision, Match},
    Cidr, Id, ObsNetwork, Record, Snapshot,
};
use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use sqlx::Row;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    net::IpAddr,
};

/// Zeitstempel unveränderter Datensätze werden höchstens so oft geschrieben.
const FLUSH_MS: i64 = 15 * 60_000;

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
}

/// Läufe, nach denen ein fehlender Datensatz als verschwunden gilt.
fn patience(kind: &str) -> i64 {
    match kind {
        "client" | "device" => 2,
        _ => 3,
    }
}

impl Store {
    /// Übernimmt einen Abgleich in einer Transaktion.
    pub async fn apply(&self, integration: i64, snap: Snapshot) -> Result<Counts> {
        let _w = self.writer.lock().await;
        let mut tx = self.pool().await.begin().await?;
        let at = now();
        let row = sqlx::query("SELECT kind, options, guard FROM integration WHERE id = ?").bind(integration).fetch_optional(&mut *tx).await?.ok_or(Error::NotFound)?;
        let source: String = row.get(0);
        let options: Value = serde_json::from_str(row.get(1)).unwrap_or_default();
        let mut guard: BTreeMap<String, i64> = serde_json::from_str(row.get(2)).unwrap_or_default();
        let mut s = Sync { tx, integration, source, options, at, counts: Counts { records: snap.records.len(), ..Default::default() }, dirty: BTreeSet::new(), fresh: BTreeSet::new() };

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
        s.link().await?;
        s.settle().await?;
        s.flush().await?;
        if let Some(jobs) = &snap.jobs {
            s.counts.records += jobs.len();
            s.counts.jobs = crate::jobs::apply(&mut s.tx, integration, jobs).await?;
        }
        let changed = s.counts.jobs + s.counts.created + s.counts.changed + s.counts.linked + s.counts.cases + s.counts.gone + s.counts.networks > 0;
        s.tx.commit().await?;
        if changed {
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
}

impl Sync {
    async fn rows(&mut self) -> Result<Vec<Row_>> {
        let rows = sqlx::query("SELECT id, record_type, external_key, attrs_hash, present, missed, entity_id, link_level FROM source_record WHERE integration_id = ?").bind(self.integration).fetch_all(&mut *self.tx).await?;
        Ok(rows
            .iter()
            .map(|r| Row_ { id: r.get(0), kind: r.get(1), key: r.get(2), hash: r.get(3), present: r.get(4), missed: r.get(5), entity: r.get(6), level: r.get(7) })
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
                sqlx::query("UPDATE source_record SET attrs = ?, attrs_hash = ?, present = 1, missed = 0, last_seen = ? WHERE id = ?").bind(attrs).bind(hash).bind(self.at).bind(o.id).execute(&mut *self.tx).await?;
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
            }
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
        sqlx::query("UPDATE source_record SET missed = ?, present = ? WHERE id = ?").bind(missed).bind(!gone).bind(r.id).execute(&mut *self.tx).await?;
        if !gone {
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
                    sqlx::query("INSERT INTO ip_range (network_id, ip_from, ip_to, type, origin) VALUES (?,?,?,'dhcp',?)").bind(id).bind(ip::to_bytes(from).to_vec()).bind(ip::to_bytes(to).to_vec()).bind(&src).execute(&mut *self.tx).await?;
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
        sqlx::query("UPDATE interface SET uplink_entity_id = ? WHERE uplink_entity_id = ?").bind(into).bind(from).execute(&mut *self.tx).await?;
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
        Ok(())
    }

    /// Zeitstempel gesammelt schreiben statt bei jedem Lauf.
    async fn flush(&mut self) -> Result<()> {
        let old = self.at - FLUSH_MS;
        let ids: Vec<(i64, Option<i64>)> = sqlx::query("SELECT id, entity_id FROM source_record WHERE integration_id = ? AND present = 1 AND missed = 0 AND last_seen <= ?").bind(self.integration).bind(old).fetch_all(&mut *self.tx).await?.iter().map(|r| (r.get(0), r.get(1))).collect();
        for (id, e) in ids {
            sqlx::query("UPDATE source_record SET last_seen = ? WHERE id = ?").bind(self.at).bind(id).execute(&mut *self.tx).await?;
            if let Some(e) = e {
                sqlx::query("UPDATE entity SET last_seen = ? WHERE id = ?").bind(self.at).bind(e).execute(&mut *self.tx).await?;
                sqlx::query("UPDATE address SET last_seen = ? WHERE state = 'observed' AND interface_id IN (SELECT id FROM interface WHERE entity_id = ? AND origin = 'sync')").bind(self.at).bind(e).execute(&mut *self.tx).await?;
            }
        }
        Ok(())
    }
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
pub(crate) async fn is_auto(tx: &mut Tx, e: i64) -> Result<bool> {
    let n: i64 = sqlx::query_scalar(
        "SELECT (SELECT COUNT(*) FROM field_override WHERE entity_id = ?1) + (SELECT COUNT(*) FROM interface WHERE entity_id = ?1 AND origin = 'manual') + (SELECT COUNT(*) FROM entity_tag WHERE entity_id = ?1) \
         + (SELECT COUNT(*) FROM custom_value WHERE entity_id = ?1) + (SELECT COUNT(*) FROM entity WHERE merged_into = ?1) + (SELECT COUNT(*) FROM source_record WHERE entity_id = ?1 AND link_level IN ('manual','kept'))",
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
    let rows = sqlx::query("SELECT integration_id, record_type, attrs, present, first_seen, last_seen, id, link_level FROM source_record WHERE entity_id = ? ORDER BY CASE source WHEN 'unraid' THEN 0 WHEN 'docker' THEN 1 ELSE 2 END, present DESC, id").bind(e).fetch_all(&mut **tx).await?;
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
    for r in sqlx::query("SELECT a.ip FROM address a JOIN interface i ON i.id = a.interface_id JOIN entity x ON x.id = i.entity_id WHERE x.host_id = ? AND a.scope = 'lan'").bind(e).fetch_all(&mut **tx).await? {
        guests.extend(ip::from_bytes(r.get(0)));
    }

    let mut made: Vec<(i64, Option<String>, HashSet<IpAddr>)> = vec![];
    let mut states: Vec<(String, String, bool)> = vec![];
    let (mut first_seen, mut last_seen): (Option<i64>, Option<i64>) = (None, None);
    let mut open = false;
    for (pos, r) in rows.iter().enumerate() {
        let (integration, kind, present): (i64, String, bool) = (r.get(0), r.get(1), r.get(3));
        let Ok(rec) = serde_json::from_str::<Record>(r.get(2)) else { continue };
        let seen: i64 = r.get(5);
        first_seen = first_seen.into_iter().chain([r.get::<i64, _>(4)]).min();
        last_seen = last_seen.into_iter().chain([seen]).max();
        states.push((kind.clone(), rec.state.clone(), present));
        if r.get::<Option<&str>, _>(7) == Some("new") && present {
            open |= sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM match_case WHERE record_id = ? AND state = 'open'").bind(r.get::<i64, _>(6)).fetch_one(&mut **tx).await? > 0;
        }
        for i in &rec.interfaces {
            let uplink: Option<i64> = match &i.uplink_key {
                Some(k) => sqlx::query_scalar("SELECT entity_id FROM source_record WHERE integration_id = ? AND record_type = 'device' AND external_key = ?").bind(integration).bind(k).fetch_optional(&mut **tx).await?.flatten().filter(|u| *u != e),
                None => None,
            };
            let at_hand = made.iter().position(|m| m.1.is_some() && m.1 == i.mac);
            let iid = match at_hand {
                Some(n) => {
                    sqlx::query("UPDATE interface SET uplink_entity_id = COALESCE(uplink_entity_id, ?) WHERE id = ?").bind(uplink).bind(made[n].0).execute(&mut **tx).await?;
                    n
                }
                None => {
                    let id: i64 = sqlx::query_scalar("INSERT INTO interface (entity_id, position, name, mac, medium, uplink_entity_id, origin) VALUES (?,?,?,?,?,?,'sync') RETURNING id")
                        .bind(e)
                        .bind(1000 + pos as i64)
                        .bind(&i.name)
                        .bind(&i.mac)
                        .bind(if nodus_core::MEDIA.contains(&i.medium.as_str()) { i.medium.as_str() } else { "other" })
                        .bind(uplink)
                        .fetch_one(&mut **tx)
                        .await?;
                    made.push((id, i.mac.clone(), HashSet::new()));
                    made.len() - 1
                }
            };
            for a in &i.addresses {
                let Ok(addr) = ip::parse_ip(&a.ip) else { continue };
                if (kind == "client" && guests.contains(&addr)) || !made[iid].2.insert(addr) {
                    continue;
                }
                let net = if a.scope == "docker_internal" { None } else { locate(&nets, addr) };
                sqlx::query("INSERT INTO address (interface_id, network_id, ip, scope, assignment, state, first_seen, last_seen) VALUES (?,?,?,?,?,?,?,?)")
                    .bind(made[iid].0)
                    .bind(net)
                    .bind(ip::to_bytes(addr).to_vec())
                    .bind(&a.scope)
                    .bind(&a.assignment)
                    .bind(if a.observed { "observed" } else { "documented" })
                    .bind(first.get(&addr).copied().or(a.observed.then_some(at)))
                    .bind(a.observed.then_some(seen))
                    .execute(&mut **tx)
                    .await?;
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
