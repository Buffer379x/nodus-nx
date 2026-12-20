use crate::{
    history::{note, Note},
    misc::one,
    merge, network, now, Error, Result, Store, Tx,
};
use nodus_core::{ip, mac, resolve, Record, ASSIGNMENTS, KINDS, MEDIA, SCOPES};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use std::{collections::BTreeMap, net::IpAddr};

/// Änderung an einem Eintrag. Nicht genannte Teile bleiben unberührt.
#[derive(Deserialize, Default, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct EntityInput {
    /// Feld → Wert, `null` hebt den manuellen Wert auf. `category` wird als Name angegeben, `host` als Nummer.
    pub set: BTreeMap<String, Option<String>>,
    /// Feld → bestätigter abweichender Quellwert („Behalten“ gewählt).
    pub ack: BTreeMap<String, Option<String>>,
    pub tags: Option<Vec<String>>,
    pub custom: BTreeMap<i64, Option<String>>,
    pub interfaces: Option<Vec<InterfaceInput>>,
    pub archived: Option<bool>,
}

#[derive(Deserialize, Debug)]
pub struct InterfaceInput {
    pub id: Option<i64>,
    pub name: Option<String>,
    pub mac: Option<String>,
    pub medium: String,
    pub uplink: Option<i64>,
    pub uplink_detail: Option<String>,
    #[serde(default)]
    pub addresses: Vec<AddressInput>,
}

#[derive(Deserialize, Debug)]
pub struct AddressInput {
    pub id: Option<i64>,
    pub ip: String,
    #[serde(default)]
    pub assignment: Option<String>,
    #[serde(default)]
    pub scope: Option<String>,
    /// Nur nötig, wenn mehrere Umgebungen dasselbe Subnetz haben.
    #[serde(default)]
    pub network: Option<i64>,
}

#[derive(Deserialize, Debug)]
pub struct Bulk {
    pub ids: Vec<i64>,
    #[serde(default)]
    pub set: BTreeMap<String, Option<String>>,
    #[serde(default)]
    pub add_tags: Vec<String>,
    #[serde(default)]
    pub remove_tags: Vec<String>,
    pub archived: Option<bool>,
}

#[derive(Serialize, Debug)]
pub struct FieldInfo {
    pub field: String,
    pub value: Option<String>,
    pub from: Option<String>,
    pub values: BTreeMap<String, String>,
    pub set_at: Option<i64>,
    pub acked: Option<String>,
}

#[derive(Serialize, Deserialize)]
struct UndoField {
    entity: i64,
    field: String,
    old: Option<String>,
    new: Option<String>,
}

#[derive(Serialize, Deserialize, Default)]
struct UndoBulk {
    fields: Vec<UndoField>,
    /// Eintrag, Schlagwort, wurde hinzugefügt
    tags: Vec<(i64, i64, bool)>,
    archived: Vec<(i64, Option<i64>)>,
}

impl Store {
    pub async fn create_entity(&self, input: EntityInput) -> Result<i64> {
        let name = input.set.get("name").cloned().flatten().unwrap_or_default();
        if name.trim().is_empty() {
            return Err(Error::invalid("name", "Bitte einen Namen eingeben."));
        }
        let _w = self.writer.lock().await;
        let mut tx = self.pool().await.begin().await?;
        let id: i64 = sqlx::query_scalar("INSERT INTO entity (created_at) VALUES (?) RETURNING id").bind(now()).fetch_one(&mut *tx).await?;
        apply(&mut tx, id, input, true).await?;
        note(&mut tx, Note { entity: Some(id), subject: name.trim(), kind: "created", field: None, old: None, new: None, op: None }).await?;
        tx.commit().await?;
        self.touched();
        Ok(id)
    }

    pub async fn update_entity(&self, id: i64, input: EntityInput) -> Result<()> {
        let _w = self.writer.lock().await;
        let mut tx = self.pool().await.begin().await?;
        exists(&mut tx, id).await?;
        apply(&mut tx, id, input, false).await?;
        tx.commit().await?;
        self.touched();
        Ok(())
    }

    /// Löscht endgültig. Der Verlauf bleibt mit dem Namen erhalten.
    pub async fn delete_entity(&self, id: i64) -> Result<()> {
        let _w = self.writer.lock().await;
        let mut tx = self.pool().await.begin().await?;
        let name = name_of(&mut tx, id).await?;
        let children: Vec<i64> = sqlx::query_scalar("SELECT id FROM entity WHERE host_id = ?").bind(id).fetch_all(&mut *tx).await?;
        sqlx::query("DELETE FROM field_override WHERE field = 'host' AND value = ?").bind(id.to_string()).execute(&mut *tx).await?;
        one(sqlx::query("DELETE FROM entity WHERE id = ?").bind(id).execute(&mut *tx).await?.rows_affected())?;
        for c in children {
            resolve_entity(&mut tx, c).await?;
        }
        note(&mut tx, Note { entity: None, subject: &name, kind: "deleted", field: None, old: None, new: None, op: None }).await?;
        tx.commit().await?;
        self.touched();
        Ok(())
    }

    /// Sammelbearbeitung, als Ganzes rückgängig zu machen.
    pub async fn bulk(&self, b: Bulk) -> Result<i64> {
        if b.ids.is_empty() {
            return Err(Error::invalid("ids", "Es ist nichts ausgewählt."));
        }
        if b.set.contains_key("name") {
            return Err(Error::invalid("set", "Der Name lässt sich nicht gesammelt setzen."));
        }
        let _w = self.writer.lock().await;
        let mut tx = self.pool().await.begin().await?;
        let op: i64 = sqlx::query_scalar("INSERT INTO operation (type, at, title, payload) VALUES ('bulk', ?, ?, '{}') RETURNING id")
            .bind(now())
            .bind(format!("{} Einträge bearbeitet", b.ids.len()))
            .fetch_one(&mut *tx)
            .await?;
        let mut undo = UndoBulk::default();
        let mut add = vec![];
        for t in &b.add_tags {
            add.push(label(&mut tx, true, t).await?);
        }
        let mut remove: Vec<i64> = vec![];
        for t in &b.remove_tags {
            remove.extend(sqlx::query_scalar::<_, i64>("SELECT id FROM tag WHERE name = ?").bind(t.trim()).fetch_optional(&mut *tx).await?);
        }
        for &id in &b.ids {
            exists(&mut tx, id).await?;
            undo.fields.extend(set_fields(&mut tx, id, &b.set, Some(op), true).await?);
            for &t in &add {
                let n = sqlx::query("INSERT OR IGNORE INTO entity_tag (entity_id, tag_id) VALUES (?,?)").bind(id).bind(t).execute(&mut *tx).await?.rows_affected();
                if n > 0 {
                    undo.tags.push((id, t, true));
                }
            }
            for &t in &remove {
                let n = sqlx::query("DELETE FROM entity_tag WHERE entity_id = ? AND tag_id = ?").bind(id).bind(t).execute(&mut *tx).await?.rows_affected();
                if n > 0 {
                    undo.tags.push((id, t, false));
                }
            }
            if let Some(on) = b.archived {
                let before: Option<i64> = sqlx::query_scalar("SELECT archived_at FROM entity WHERE id = ?").bind(id).fetch_one(&mut *tx).await?;
                if before.is_some() != on {
                    archive(&mut tx, id, on, Some(op)).await?;
                    undo.archived.push((id, before));
                }
            }
        }
        sqlx::query("UPDATE operation SET payload = ? WHERE id = ?").bind(serde_json::to_string(&undo)?).bind(op).execute(&mut *tx).await?;
        tx.commit().await?;
        self.touched();
        Ok(op)
    }

    /// Nimmt einen Vorgang zurück. Werte, die danach von Hand geändert wurden, bleiben.
    pub async fn undo(&self, op: i64) -> Result<()> {
        let _w = self.writer.lock().await;
        let mut tx = self.pool().await.begin().await?;
        let row = sqlx::query("SELECT type, payload FROM operation WHERE id = ? AND undone_at IS NULL").bind(op).fetch_optional(&mut *tx).await?.ok_or(Error::NotFound)?;
        let payload: String = row.get(1);
        match row.get::<&str, _>(0) {
            "merge" => merge::undo_merge(&mut tx, serde_json::from_str(&payload)?).await?,
            "split" => merge::undo_split(&mut tx, serde_json::from_str(&payload)?).await?,
            "separate" => merge::undo_case(&mut tx, serde_json::from_str(&payload)?).await?,
            _ => undo_bulk(&mut tx, serde_json::from_str(&payload)?).await?,
        }
        sqlx::query("UPDATE operation SET undone_at = ? WHERE id = ?").bind(now()).bind(op).execute(&mut *tx).await?;
        tx.commit().await?;
        self.touched();
        Ok(())
    }
    /// Alle Felder mit Werten je Quelle.
    pub async fn fields(&self, id: i64) -> Result<Vec<FieldInfo>> {
        let mut tx = self.pool().await.begin().await?;
        exists(&mut tx, id).await?;
        let v = values(&mut tx, id).await?;
        let mut out = vec![];
        for f in resolve::FIELDS {
            let Some(x) = v.get(f) else { continue };
            let list: Vec<(&str, &str)> = x.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
            let eff = resolve::effective(f, &list);
            let (value, from) = (eff.as_ref().map(|e| e.value.to_string()), eff.map(|e| e.from.to_string()));
            let mut shown = BTreeMap::new();
            for (s, raw) in x {
                if let Some(t) = show(&mut tx, f, Some(raw)).await? {
                    shown.insert(s.clone(), t);
                }
            }
            let row: Option<(Option<i64>, Option<String>)> = sqlx::query_as("SELECT set_at, acked_value FROM field_override WHERE entity_id = ? AND field = ?").bind(id).bind(f).fetch_optional(&mut *tx).await?;
            let (set_at, acked) = row.unwrap_or((None, None));
            out.push(FieldInfo { field: f.into(), value: show(&mut tx, f, value.as_deref()).await?, from, values: shown, set_at, acked });
        }
        Ok(out)
    }
}

async fn undo_bulk(tx: &mut Tx, u: UndoBulk) -> Result<()> {
    for f in u.fields {
        let cur: Option<String> = override_of(tx, f.entity, &f.field).await?;
        if cur != f.new || exists(tx, f.entity).await.is_err() {
            continue;
        }
        put_override(tx, f.entity, &f.field, f.old.as_deref()).await?;
        let (o, n) = (show(tx, &f.field, cur.as_deref()).await?, show(tx, &f.field, f.old.as_deref()).await?);
        resolve_entity(tx, f.entity).await?;
        let name = name_of(tx, f.entity).await?;
        note(tx, Note { entity: Some(f.entity), subject: &name, kind: "undo", field: Some(&f.field), old: o.as_deref(), new: n.as_deref(), op: None }).await?;
    }
    for (e, t, added) in u.tags {
        let q = if added { sqlx::query("DELETE FROM entity_tag WHERE entity_id = ? AND tag_id = ?") } else { sqlx::query("INSERT OR IGNORE INTO entity_tag (entity_id, tag_id) SELECT e.id, t.id FROM entity e, tag t WHERE e.id = ? AND t.id = ?") };
        q.bind(e).bind(t).execute(&mut **tx).await?;
    }
    for (e, before) in u.archived {
        if exists(tx, e).await.is_ok() {
            archive(tx, e, before.is_some(), None).await?;
        }
    }
    Ok(())
}

pub(crate) async fn exists(tx: &mut Tx, id: i64) -> Result<()> {
    sqlx::query_scalar::<_, i64>("SELECT id FROM entity WHERE id = ?").bind(id).fetch_optional(&mut **tx).await?.map(|_| ()).ok_or(Error::NotFound)
}

pub(crate) async fn name_of(tx: &mut Tx, id: i64) -> Result<String> {
    sqlx::query_scalar("SELECT name FROM entity WHERE id = ?").bind(id).fetch_optional(&mut **tx).await?.ok_or(Error::NotFound)
}

async fn apply(tx: &mut Tx, id: i64, input: EntityInput, fresh: bool) -> Result<()> {
    set_fields(tx, id, &input.set, None, !fresh).await?;
    for (field, ack) in &input.ack {
        if resolve::FIELDS.contains(&field.as_str()) {
            sqlx::query("UPDATE field_override SET acked_value = ? WHERE entity_id = ? AND field = ?")
                .bind(ack.as_deref().map(str::trim).filter(|s| !s.is_empty()))
                .bind(id)
                .bind(field)
                .execute(&mut **tx)
                .await?;
        }
    }
    let name = name_of(tx, id).await?;
    if let Some(tags) = input.tags {
        let mut want = vec![];
        for t in tags.iter().filter(|t| !t.trim().is_empty()) {
            want.push(label(tx, true, t).await?);
        }
        let before = tag_names(tx, id).await?;
        sqlx::query("DELETE FROM entity_tag WHERE entity_id = ?").bind(id).execute(&mut **tx).await?;
        for t in want {
            sqlx::query("INSERT OR IGNORE INTO entity_tag (entity_id, tag_id) VALUES (?,?)").bind(id).bind(t).execute(&mut **tx).await?;
        }
        let after = tag_names(tx, id).await?;
        if !fresh && before != after {
            note(tx, Note { entity: Some(id), subject: &name, kind: "changed", field: Some("tags"), old: before.as_deref(), new: after.as_deref(), op: None }).await?;
        }
    }
    for (field, value) in &input.custom {
        set_custom(tx, id, &name, *field, value.as_deref(), fresh).await?;
    }
    if let Some(ifs) = input.interfaces {
        set_interfaces(tx, id, &name, ifs, fresh).await?;
    }
    if let Some(on) = input.archived {
        let before: Option<i64> = sqlx::query_scalar("SELECT archived_at FROM entity WHERE id = ?").bind(id).fetch_one(&mut **tx).await?;
        if before.is_some() != on {
            archive(tx, id, on, None).await?;
        }
    }
    Ok(())
}

async fn archive(tx: &mut Tx, id: i64, on: bool, op: Option<i64>) -> Result<()> {
    // Von Hand archiviert oder zurückgeholt: Die Quelle holt es nicht mehr selbst zurück.
    sqlx::query("UPDATE entity SET archived_at = ?, archived_by = NULL WHERE id = ?").bind(on.then(now)).bind(id).execute(&mut **tx).await?;
    let name = name_of(tx, id).await?;
    note(tx, Note { entity: Some(id), subject: &name, kind: if on { "archived" } else { "restored" }, field: None, old: None, new: None, op }).await
}

async fn tag_names(tx: &mut Tx, id: i64) -> Result<Option<String>> {
    let v: Vec<String> = sqlx::query_scalar("SELECT t.name FROM entity_tag x JOIN tag t ON t.id = x.tag_id WHERE x.entity_id = ? ORDER BY t.name").bind(id).fetch_all(&mut **tx).await?;
    Ok((!v.is_empty()).then(|| v.join(", ")))
}

/// Findet Kategorie oder Schlagwort über den Namen, legt sonst an.
async fn label(tx: &mut Tx, tag: bool, name: &str) -> Result<i64> {
    let name = crate::misc::clean_name(name, if tag { "tags" } else { "category" }, 60)?;
    let (find, add) = if tag {
        ("SELECT id FROM tag WHERE name = ?", "INSERT INTO tag (name) VALUES (?) RETURNING id")
    } else {
        ("SELECT id FROM category WHERE name = ?", "INSERT INTO category (name) VALUES (?) RETURNING id")
    };
    match sqlx::query_scalar(find).bind(&name).fetch_optional(&mut **tx).await? {
        Some(id) => Ok(id),
        None => Ok(sqlx::query_scalar(add).bind(&name).fetch_one(&mut **tx).await?),
    }
}

pub(crate) async fn override_of(tx: &mut Tx, id: i64, field: &str) -> Result<Option<String>> {
    Ok(sqlx::query_scalar("SELECT value FROM field_override WHERE entity_id = ? AND field = ?").bind(id).bind(field).fetch_optional(&mut **tx).await?)
}

pub(crate) async fn put_override(tx: &mut Tx, id: i64, field: &str, value: Option<&str>) -> Result<()> {
    match value {
        Some(v) => {
            sqlx::query("INSERT INTO field_override (entity_id, field, value, set_at, acked_value) VALUES (?,?,?,?,NULL) ON CONFLICT (entity_id, field) DO UPDATE SET value = excluded.value, set_at = excluded.set_at, acked_value = NULL")
                .bind(id)
                .bind(field)
                .bind(v)
                .bind(now())
                .execute(&mut **tx)
                .await?
        }
        None => sqlx::query("DELETE FROM field_override WHERE entity_id = ? AND field = ?").bind(id).bind(field).execute(&mut **tx).await?,
    };
    Ok(())
}

/// Text für Anzeige und Verlauf: Nummern von Kategorie und Host werden zu Namen.
pub(crate) async fn show(tx: &mut Tx, field: &str, value: Option<&str>) -> Result<Option<String>> {
    let Some(v) = value else { return Ok(None) };
    Ok(match field {
        "category" => sqlx::query_scalar("SELECT name FROM category WHERE id = ?").bind(v.parse::<i64>().unwrap_or(0)).fetch_optional(&mut **tx).await?,
        "host" => sqlx::query_scalar("SELECT name FROM entity WHERE id = ?").bind(v.parse::<i64>().unwrap_or(0)).fetch_optional(&mut **tx).await?,
        "kind" => Some(nodus_core::kind_name(v).to_string()),
        _ => Some(v.to_string()),
    })
}

async fn set_fields(tx: &mut Tx, id: i64, set: &BTreeMap<String, Option<String>>, op: Option<i64>, log: bool) -> Result<Vec<UndoField>> {
    let mut out = vec![];
    for (field, raw) in set {
        let Some(&field) = resolve::FIELDS.iter().find(|f| *f == field) else {
            return Err(Error::invalid("set", format!("Unbekanntes Feld „{field}“.")));
        };
        let value = check_field(tx, id, field, raw.as_deref().map(str::trim).filter(|s| !s.is_empty())).await?;
        let old = override_of(tx, id, field).await?;
        if old == value {
            continue;
        }
        put_override(tx, id, field, value.as_deref()).await?;
        out.push(UndoField { entity: id, field: field.into(), old, new: value });
    }
    resolve_entity(tx, id).await?;
    let name = name_of(tx, id).await?;
    if name.is_empty() {
        return Err(Error::invalid("name", "Bitte einen Namen eingeben."));
    }
    if log {
        for u in &out {
            let (o, n) = (show(tx, &u.field, u.old.as_deref()).await?, show(tx, &u.field, u.new.as_deref()).await?);
            note(tx, Note { entity: Some(id), subject: &name, kind: "changed", field: Some(&u.field), old: o.as_deref(), new: n.as_deref(), op }).await?;
        }
    }
    Ok(out)
}

pub(crate) fn check_url(v: &str) -> bool {
    let l = v.to_ascii_lowercase();
    (l.starts_with("http://") || l.starts_with("https://")) && !v.chars().any(|c| c.is_whitespace() || c.is_control())
}

async fn check_field(tx: &mut Tx, id: i64, field: &'static str, value: Option<&str>) -> Result<Option<String>> {
    let Some(v) = value else { return Ok(None) };
    let max = if field == "description" { 4000 } else { 300 };
    if v.chars().count() > max {
        return Err(Error::invalid(field, format!("Höchstens {max} Zeichen.")));
    }
    Ok(Some(match field {
        "kind" if !KINDS.iter().any(|k| k.0 == v) => return Err(Error::invalid(field, "Unbekannte Objektart.")),
        "url" if !check_url(v) => return Err(Error::invalid(field, "Die Adresse muss mit http:// oder https:// beginnen.")),
        "disk_made" | "disk_bought" if !is_date(v) => return Err(Error::invalid(field, "Bitte ein Datum als JJJJ-MM-TT eingeben.")),
        "disk_fw_update" if !matches!(v.to_ascii_lowercase().as_str(), "ja" | "nein") => return Err(Error::invalid(field, "Erwartet wird ja oder nein.")),
        "category" => label(tx, false, v).await?.to_string(),
        "host" => {
            let h: i64 = v.parse().map_err(|_| Error::invalid(field, "Unbekannter Host."))?;
            exists(tx, h).await.map_err(|_| Error::invalid(field, "Unbekannter Host."))?;
            // Kein Kreis: der Weg nach oben darf nicht hier ankommen.
            let mut cur = Some(h);
            let mut steps = 0;
            while let Some(c) = cur {
                steps += 1;
                if c == id || steps > 32 {
                    return Err(Error::invalid(field, "Ein Eintrag kann nicht auf sich selbst laufen."));
                }
                cur = sqlx::query_scalar("SELECT host_id FROM entity WHERE id = ?").bind(c).fetch_one(&mut **tx).await?;
            }
            h.to_string()
        }
        _ => v.to_string(),
    }))
}

/// Feld → Quelle → Wert.
async fn values(tx: &mut Tx, id: i64) -> Result<BTreeMap<String, BTreeMap<String, String>>> {
    let mut m: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for r in sqlx::query("SELECT source, attrs, integration_id FROM source_record WHERE entity_id = ? ORDER BY present, last_seen, id").bind(id).fetch_all(&mut **tx).await? {
        let rec: Record = serde_json::from_str(r.get(1)).unwrap_or_default();
        let src: String = r.get(0);
        for (k, v) in rec.fields {
            if resolve::FIELDS.contains(&k.as_str()) && k != "host" && k != "category" && !v.is_empty() {
                m.entry(k).or_default().insert(src.clone(), v);
            }
        }
        for (ek, fk) in [("serial", "disk_serial"), ("firmware", "disk_firmware"), ("interface", "disk_interface"), ("media", "disk_media")] {
            if let Some(v) = rec.extra.get(ek).filter(|v| !v.trim().is_empty()) {
                m.entry(fk.into()).or_default().insert(src.clone(), v.trim().into());
            }
        }
        if let Some(raw_size) = rec.extra.get("size").and_then(|s| s.parse::<f64>().ok()).filter(|b| *b > 0.0) {
            let fmt = if raw_size >= 1e12 {
                format!("{:.2} TB", raw_size / 1e12).replace('.', ",").replace(",00 ", " ")
            } else {
                format!("{:.0} GB", raw_size / 1e9)
            };
            m.entry("disk_size".into()).or_default().insert(src.clone(), fmt);
        }
        if let Some(h) = rec.host {
            let host: Option<i64> = sqlx::query_scalar("SELECT entity_id FROM source_record WHERE integration_id = ? AND record_type = 'host' AND external_key = ?").bind(r.get::<i64, _>(2)).bind(h).fetch_optional(&mut **tx).await?.flatten();
            if let Some(h) = host.filter(|h| *h != id) {
                m.entry("host".into()).or_default().insert(r.get(0), h.to_string());
            }
        }
    }
    for r in sqlx::query("SELECT field, value FROM field_override WHERE entity_id = ?").bind(id).fetch_all(&mut **tx).await? {
        m.entry(r.get(0)).or_default().insert("manual".into(), r.get(1));
    }
    Ok(m)
}

/// Berechnet die angezeigten Werte neu.
pub(crate) async fn resolve_entity(tx: &mut Tx, id: i64) -> Result<()> {
    let v = values(tx, id).await?;
    let get = |f: &str| -> Option<String> {
        let list: Vec<(&str, &str)> = v.get(f)?.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
        resolve::effective(f, &list).map(|e| e.value.to_string())
    };
    let num = |f: &str| get(f).and_then(|s| s.parse::<i64>().ok());
    let name = get("name").or_else(|| get("hostname")).unwrap_or_default();
    sqlx::query(
        "UPDATE entity SET name=?, kind=?, hostname=?, category_id=(SELECT id FROM category WHERE id=?), host_id=(SELECT id FROM entity WHERE id=?), \
         vendor=?, model=?, os=?, location=?, description=?, url=?, image=?, netmode=?, ports=?, \
         bay=?, disk_media=?, disk_size=?, disk_rpm=?, disk_cache=?, disk_interface=?, disk_serial=?, disk_firmware=?, disk_fw_update=?, disk_made=?, disk_bought=? WHERE id=?",
    )
    .bind(name)
    .bind(get("kind").unwrap_or_else(|| "unknown".into()))
    .bind(get("hostname"))
    .bind(num("category"))
    .bind(num("host"))
    .bind(get("vendor"))
    .bind(get("model"))
    .bind(get("os"))
    .bind(get("location"))
    .bind(get("description"))
    .bind(get("url"))
    .bind(get("image"))
    .bind(get("netmode"))
    .bind(get("ports"))
    .bind(get("bay"))
    .bind(get("disk_media"))
    .bind(get("disk_size"))
    .bind(get("disk_rpm"))
    .bind(get("disk_cache"))
    .bind(get("disk_interface"))
    .bind(get("disk_serial"))
    .bind(get("disk_firmware"))
    .bind(get("disk_fw_update"))
    .bind(get("disk_made"))
    .bind(get("disk_bought"))
    .bind(id)
    .execute(&mut **tx)
    .await?;
    Ok(())
}

async fn set_custom(tx: &mut Tx, id: i64, name: &str, field: i64, value: Option<&str>, fresh: bool) -> Result<()> {
    let Some(f) = sqlx::query("SELECT name, type, options FROM custom_field WHERE id = ?").bind(field).fetch_optional(&mut **tx).await? else {
        return Err(Error::invalid("custom", "Dieses Feld gibt es nicht."));
    };
    let (fname, kind): (String, String) = (f.get(0), f.get(1));
    let value = value.map(str::trim).filter(|s| !s.is_empty());
    if let Some(v) = value {
        let bad = match kind.as_str() {
            "number" => v.replace(',', ".").parse::<f64>().is_err().then(|| "eine Zahl".to_string()),
            "date" => (!is_date(v)).then(|| "ein Datum (JJJJ-MM-TT)".into()),
            "url" => (!check_url(v)).then(|| "eine Adresse mit http:// oder https://".into()),
            "bool" => (!matches!(v, "ja" | "nein")).then(|| "ja oder nein".into()),
            "select" => {
                let o: Vec<String> = serde_json::from_str(f.get(2)).unwrap_or_default();
                (!o.iter().any(|x| x == v)).then(|| format!("einer dieser Werte: {}", o.join(", ")))
            }
            _ => (v.chars().count() > 2000).then(|| "höchstens 2000 Zeichen".into()),
        };
        if let Some(b) = bad {
            return Err(Error::invalid("custom", format!("{fname}: erwartet wird {b}.")));
        }
    }
    let old: Option<String> = sqlx::query_scalar("SELECT value FROM custom_value WHERE entity_id = ? AND field_id = ?").bind(id).bind(field).fetch_optional(&mut **tx).await?;
    if old.as_deref() == value {
        return Ok(());
    }
    match value {
        Some(v) => {
            sqlx::query("INSERT INTO custom_value (entity_id, field_id, value) VALUES (?,?,?) ON CONFLICT (entity_id, field_id) DO UPDATE SET value = excluded.value")
                .bind(id)
                .bind(field)
                .bind(v)
                .execute(&mut **tx)
                .await?
        }
        None => sqlx::query("DELETE FROM custom_value WHERE entity_id = ? AND field_id = ?").bind(id).bind(field).execute(&mut **tx).await?,
    };
    if !fresh {
        note(tx, Note { entity: Some(id), subject: name, kind: "changed", field: Some(&fname), old: old.as_deref(), new: value, op: None }).await?;
    }
    Ok(())
}

fn is_date(v: &str) -> bool {
    let p: Vec<&str> = v.split('-').collect();
    let n = |i: usize| p.get(i).and_then(|s| s.parse::<u32>().ok()).unwrap_or(0);
    if p.len() != 3 || p[0].len() != 4 || p[1].len() != 2 || p[2].len() != 2 {
        return false;
    }
    let leap = n(0) % 4 == 0 && (n(0) % 100 != 0 || n(0) % 400 == 0);
    let days = match n(1) {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => 0,
    };
    (1..=days).contains(&n(2))
}

fn opt(s: Option<String>, field: &'static str) -> Result<Option<String>> {
    let t = s.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    match &t {
        Some(x) if x.chars().count() > 120 => Err(Error::invalid(field, "Höchstens 120 Zeichen.")),
        _ => Ok(t),
    }
}

/// Eine Schnittstelle als Zeile für den Verlauf.
async fn describe(tx: &mut Tx, id: i64) -> Result<BTreeMap<i64, String>> {
    let mut out = BTreeMap::new();
    for r in sqlx::query("SELECT i.id, i.name, i.mac, i.medium, u.name, i.uplink_detail FROM interface i LEFT JOIN entity u ON u.id = i.uplink_entity_id WHERE i.entity_id = ? AND i.origin = 'manual'").bind(id).fetch_all(&mut **tx).await? {
        let iid: i64 = r.get(0);
        let medium: &str = r.get(3);
        let mut p = vec![r.get::<Option<String>, _>(1).unwrap_or_else(|| match medium { "lan" => "LAN", "wifi" => "WLAN", "virtual" => "virtuell", _ => "Schnittstelle" }.into())];
        for a in sqlx::query("SELECT ip FROM address WHERE interface_id = ? ORDER BY id").bind(iid).fetch_all(&mut **tx).await? {
            p.extend(ip::from_bytes(a.get(0)).map(|x| x.to_string()));
        }
        p.extend(r.get::<Option<String>, _>(2));
        p.extend(r.get::<Option<String>, _>(4));
        p.extend(r.get::<Option<String>, _>(5));
        out.insert(iid, p.join(" "));
    }
    Ok(out)
}

async fn set_interfaces(tx: &mut Tx, id: i64, name: &str, list: Vec<InterfaceInput>, fresh: bool) -> Result<()> {
    let before = describe(tx, id).await?;
    let mut keep = vec![];
    for (pos, i) in list.into_iter().enumerate() {
        if !MEDIA.contains(&i.medium.as_str()) {
            return Err(Error::invalid("interfaces", "Unbekannte Art der Schnittstelle."));
        }
        let m = mac::normalize(i.mac.as_deref().unwrap_or("")).map_err(|e| Error::invalid("mac", e))?;
        let (label, detail) = (opt(i.name, "interfaces")?, opt(i.uplink_detail, "interfaces")?);
        if let Some(u) = i.uplink {
            exists(tx, u).await.map_err(|_| Error::invalid("interfaces", "Das verbundene Gerät gibt es nicht."))?;
            if u == id {
                return Err(Error::invalid("interfaces", "Eine Schnittstelle kann nicht mit dem eigenen Gerät verbunden sein."));
            }
        }
        let iid: i64 = match i.id {
            Some(x) => sqlx::query_scalar("UPDATE interface SET position=?, name=?, mac=?, medium=?, uplink_entity_id=?, uplink_detail=? WHERE id=? AND entity_id=? AND origin='manual' RETURNING id")
                .bind(pos as i64)
                .bind(label)
                .bind(m)
                .bind(&i.medium)
                .bind(i.uplink)
                .bind(detail)
                .bind(x)
                .bind(id)
                .fetch_optional(&mut **tx)
                .await?
                .ok_or(Error::NotFound)?,
            None => {
                sqlx::query_scalar("INSERT INTO interface (entity_id, position, name, mac, medium, uplink_entity_id, uplink_detail) VALUES (?,?,?,?,?,?,?) RETURNING id")
                    .bind(id)
                    .bind(pos as i64)
                    .bind(label)
                    .bind(m)
                    .bind(&i.medium)
                    .bind(i.uplink)
                    .bind(detail)
                    .fetch_one(&mut **tx)
                    .await?
            }
        };
        keep.push(iid);
        set_addresses(tx, iid, i.addresses).await?;
    }
    for old in before.keys().filter(|k| !keep.contains(k)) {
        sqlx::query("DELETE FROM interface WHERE id = ? AND origin = 'manual'").bind(old).execute(&mut **tx).await?;
    }
    if fresh {
        return Ok(());
    }
    let after = describe(tx, id).await?;
    for k in before.keys().chain(after.keys().filter(|k| !before.contains_key(k))) {
        let (o, n) = (before.get(k).map(String::as_str), after.get(k).map(String::as_str));
        if o != n {
            note(tx, Note { entity: Some(id), subject: name, kind: "changed", field: Some("interface"), old: o, new: n, op: None }).await?;
        }
    }
    Ok(())
}

async fn set_addresses(tx: &mut Tx, iface: i64, list: Vec<AddressInput>) -> Result<()> {
    let mut keep: Vec<i64> = vec![];
    let mut seen: Vec<IpAddr> = vec![];
    for a in list {
        let addr = ip::parse_ip(&a.ip).map_err(|e| Error::invalid("ip", format!("{}: {e}", a.ip.trim())))?;
        if seen.contains(&addr) {
            return Err(Error::invalid("ip", format!("{addr} steht zweimal an derselben Schnittstelle.")));
        }
        seen.push(addr);
        let assignment = a.assignment.unwrap_or_else(|| "unknown".into());
        let scope = a.scope.unwrap_or_else(|| "lan".into());
        if !ASSIGNMENTS.contains(&assignment.as_str()) || !SCOPES.contains(&scope.as_str()) {
            return Err(Error::invalid("ip", "Unbekannte Zuweisung."));
        }
        let (net, auto) = match a.network {
            Some(n) => {
                let cidr: Option<String> = sqlx::query_scalar("SELECT cidr FROM network WHERE id = ?").bind(n).fetch_optional(&mut **tx).await?;
                let fits = cidr.and_then(|c| c.parse::<nodus_core::Cidr>().ok()).is_some_and(|c| c.contains(addr));
                if !fits {
                    return Err(Error::invalid("ip", format!("{addr} liegt nicht im gewählten Netz.")));
                }
                (Some(n), false)
            }
            None => (nodus_core::locate(&network::list(tx).await?, addr), true),
        };
        let bytes = ip::to_bytes(addr).to_vec();
        let id: Option<i64> = match a.id {
            Some(x) => {
                // Neue Adresse heißt neue Beobachtung, alte Zeitstempel gelten nicht weiter.
                sqlx::query_scalar(
                    "UPDATE address SET first_seen = CASE WHEN ip = ?1 THEN first_seen END, last_seen = CASE WHEN ip = ?1 THEN last_seen END, \
                     state = CASE WHEN ip = ?1 THEN state ELSE 'documented' END, ip = ?1, network_id = ?2, network_auto = ?3, scope = ?4, assignment = ?5 WHERE id = ?6 AND interface_id = ?7 RETURNING id",
                )
                .bind(&bytes)
                .bind(net)
                .bind(auto)
                .bind(&scope)
                .bind(&assignment)
                .bind(x)
                .bind(iface)
                .fetch_optional(&mut **tx)
                .await?
            }
            None => None,
        };
        keep.push(match id {
            Some(x) => x,
            None => {
                sqlx::query_scalar("INSERT INTO address (interface_id, network_id, network_auto, ip, scope, assignment) VALUES (?,?,?,?,?,?) RETURNING id")
                    .bind(iface)
                    .bind(net)
                    .bind(auto)
                    .bind(&bytes)
                    .bind(&scope)
                    .bind(&assignment)
                    .fetch_one(&mut **tx)
                    .await?
            }
        });
    }
    for old in sqlx::query_scalar::<_, i64>("SELECT id FROM address WHERE interface_id = ?").bind(iface).fetch_all(&mut **tx).await? {
        if !keep.contains(&old) {
            sqlx::query("DELETE FROM address WHERE id = ?").bind(old).execute(&mut **tx).await?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::is_date;

    #[test]
    fn dates() {
        for d in ["2026-12-03", "2024-02-29"] {
            assert!(is_date(d), "{d}");
        }
        for d in ["2026-02-29", "2026-13-01", "03.12.2026", "2026-1-1", "2026-04-31", ""] {
            assert!(!is_date(d), "{d}");
        }
    }
}
