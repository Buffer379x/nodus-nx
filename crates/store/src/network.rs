use crate::{
    history::{note, Note},
    misc::{clean_name, dup, one},
    Error, Result, Store, Tx,
};
use nodus_core::{ip, locate, Cidr};
use serde::Deserialize;
use sqlx::Row;

#[derive(Deserialize, Debug)]
pub struct NetworkInput {
    pub cidr: String,
    pub name: String,
    pub vlan: Option<i64>,
    pub description: Option<String>,
    pub gateway: Option<String>,
    #[serde(default)]
    pub domain: Option<String>,
}

#[derive(Deserialize, Debug)]
pub struct RangeInput {
    pub from: String,
    pub to: Option<String>,
    #[serde(rename = "type")]
    pub kind: String,
    pub label: Option<String>,
    #[serde(default)]
    pub color: Option<u8>,
}

pub(crate) async fn list(tx: &mut Tx) -> Result<Vec<(i64, String, Cidr)>> {
    let rows = sqlx::query("SELECT id, routing_domain, cidr FROM network").fetch_all(&mut **tx).await?;
    Ok(rows.iter().filter_map(|r| Some((r.get(0), r.get(1), r.get::<&str, _>(2).parse().ok()?))).collect())
}

/// Ordnet automatisch zugeordnete Adressen nach einer Änderung der Netze neu zu.
pub(crate) async fn relocate(tx: &mut Tx) -> Result<()> {
    let nets = list(tx).await?;
    for r in sqlx::query("SELECT id, ip, network_id, network_auto FROM address").fetch_all(&mut **tx).await? {
        let (id, old, auto): (i64, Option<i64>, bool) = (r.get(0), r.get(2), r.get(3));
        let Some(addr) = ip::from_bytes(r.get(1)) else { continue };
        // Von Hand gewähltes Netz gilt, solange es die Adresse enthält.
        if !auto && nets.iter().any(|n| Some(n.0) == old && n.2.contains(addr)) {
            continue;
        }
        let new = locate(&nets, addr);
        if new != old || !auto {
            sqlx::query("UPDATE address SET network_id = ?, network_auto = 1 WHERE id = ?").bind(new).bind(id).execute(&mut **tx).await?;
        }
    }
    Ok(())
}

impl Store {
    pub async fn save_network(&self, id: Option<i64>, n: NetworkInput) -> Result<i64> {
        let cidr: Cidr = n.cidr.parse().map_err(|e: &str| Error::invalid("cidr", e))?;
        let name = clean_name(&n.name, "name", 60)?;
        if n.vlan.is_some_and(|v| !(1..=4094).contains(&v)) {
            return Err(Error::invalid("vlan", "Eine VLAN-Nummer liegt zwischen 1 und 4094."));
        }
        let gateway = match n.gateway.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(g) => {
                let g = ip::parse_ip(g).map_err(|e| Error::invalid("gateway", e))?;
                if !cidr.contains(g) || cidr.is_edge(ip::to_num(g)) {
                    return Err(Error::invalid("gateway", format!("Das Gateway muss eine nutzbare Adresse in {cidr} sein.")));
                }
                Some(g.to_string())
            }
            None => None,
        };
        let domain = n.domain.as_deref().map(str::trim).filter(|s| !s.is_empty()).unwrap_or("default").to_string();
        let desc = n.description.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        if desc.as_ref().is_some_and(|d| d.chars().count() > 500) || domain.chars().count() > 60 {
            return Err(Error::invalid("description", "Höchstens 500 Zeichen."));
        }
        let msg = "Dieses Netz gibt es in dieser Umgebung schon.";
        let _w = self.writer.lock().await;
        let mut tx = self.pool().await.begin().await?;
        if let Some(id) = id {
            for r in sqlx::query("SELECT ip_from, ip_to FROM ip_range WHERE network_id = ?").bind(id).fetch_all(&mut *tx).await? {
                let inside = [r.get::<&[u8], _>(0), r.get(1)].into_iter().all(|b| ip::from_bytes(b).is_some_and(|x| cidr.contains(x)));
                if !inside {
                    return Err(Error::invalid("cidr", "Ein Bereich läge außerhalb. Bitte zuerst die Bereiche anpassen."));
                }
            }
        }
        let show = format!("{name}, {cidr}");
        let nid: i64 = match id {
            Some(id) => {
                let old = sqlx::query("SELECT name, cidr, vlan, gateway, description FROM network WHERE id = ?").bind(id).fetch_optional(&mut *tx).await?.ok_or(Error::NotFound)?;
                sqlx::query("UPDATE network SET routing_domain=?, cidr=?, vlan=?, name=?, description=?, gateway=? WHERE id=?")
                    .bind(&domain)
                    .bind(cidr.to_string())
                    .bind(n.vlan)
                    .bind(&name)
                    .bind(&desc)
                    .bind(&gateway)
                    .bind(id)
                    .execute(&mut *tx)
                    .await
                    .map_err(|e| dup(e, "cidr", msg))?;
                let num = |v: Option<i64>| v.map(|x| x.to_string());
                let pairs = [
                    ("name", Some(old.get::<String, _>(0)), Some(name.clone())),
                    ("cidr", Some(old.get(1)), Some(cidr.to_string())),
                    ("vlan", num(old.get(2)), num(n.vlan)),
                    ("gateway", old.get(3), gateway.clone()),
                    ("description", old.get(4), desc.clone()),
                ];
                for (f, o, w) in pairs.iter().filter(|p| p.1 != p.2) {
                    note(&mut tx, Note { entity: None, subject: &name, kind: "network", field: Some(f), old: o.as_deref(), new: w.as_deref(), op: None }).await?;
                }
                id
            }
            None => {
                let id = sqlx::query_scalar("INSERT INTO network (routing_domain, cidr, vlan, name, description, gateway) VALUES (?,?,?,?,?,?) RETURNING id")
                    .bind(&domain)
                    .bind(cidr.to_string())
                    .bind(n.vlan)
                    .bind(&name)
                    .bind(&desc)
                    .bind(&gateway)
                    .fetch_one(&mut *tx)
                    .await
                    .map_err(|e| dup(e, "cidr", msg))?;
                note(&mut tx, Note { entity: None, subject: &name, kind: "network", field: None, old: None, new: Some(&show), op: None }).await?;
                id
            }
        };
        relocate(&mut tx).await?;
        tx.commit().await?;
        self.touched();
        Ok(nid)
    }

    /// Entfernt das Netz. Adressen bleiben an ihren Schnittstellen.
    pub async fn delete_network(&self, id: i64) -> Result<()> {
        let _w = self.writer.lock().await;
        let mut tx = self.pool().await.begin().await?;
        let r = sqlx::query("SELECT name, cidr FROM network WHERE id = ?").bind(id).fetch_optional(&mut *tx).await?.ok_or(Error::NotFound)?;
        let (name, cidr): (String, String) = (r.get(0), r.get(1));
        sqlx::query("DELETE FROM network WHERE id = ?").bind(id).execute(&mut *tx).await?;
        relocate(&mut tx).await?;
        note(&mut tx, Note { entity: None, subject: &name, kind: "network", field: None, old: Some(&format!("{name}, {cidr}")), new: None, op: None }).await?;
        tx.commit().await?;
        self.touched();
        Ok(())
    }

    pub async fn save_range(&self, net: i64, id: Option<i64>, r: RangeInput) -> Result<i64> {
        let from = ip::parse_ip(&r.from).map_err(|e| Error::invalid("from", e))?;
        let to = match r.to.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(t) => ip::parse_ip(t).map_err(|e| Error::invalid("to", e))?,
            None => from,
        };
        if !["dhcp", "reserved"].contains(&r.kind.as_str()) {
            return Err(Error::invalid("type", "Ein Bereich ist DHCP oder reserviert."));
        }
        if ip::order(from) > ip::order(to) {
            return Err(Error::invalid("to", "Das Ende liegt vor dem Anfang."));
        }
        let label = r.label.map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
        if label.as_ref().is_some_and(|l| l.chars().count() > 120) {
            return Err(Error::invalid("label", "Höchstens 120 Zeichen."));
        }
        if r.color.is_some_and(|c| c > 8) {
            return Err(Error::invalid("color", "Bitte eine der neun vorgegebenen Farben wählen."));
        }
        let _w = self.writer.lock().await;
        let mut tx = self.pool().await.begin().await?;
        let row = sqlx::query("SELECT cidr, name FROM network WHERE id = ?").bind(net).fetch_optional(&mut *tx).await?.ok_or(Error::NotFound)?;
        let (cidr, name): (String, String) = (row.get(0), row.get(1));
        let c: Cidr = cidr.parse().map_err(|_| Error::NotFound)?;
        if !c.contains(from) || !c.contains(to) {
            return Err(Error::invalid("from", format!("Der Bereich muss in {cidr} liegen.")));
        }
        for o in sqlx::query("SELECT ip_from, ip_to FROM ip_range WHERE network_id = ? AND type = ? AND id <> ?").bind(net).bind(&r.kind).bind(id.unwrap_or(0)).fetch_all(&mut *tx).await? {
            if let (Some(a), Some(b)) = (ip::from_bytes(o.get(0)), ip::from_bytes(o.get(1)))
                && ip::order(a) <= ip::order(to)
                && ip::order(from) <= ip::order(b)
            {
                return Err(Error::invalid("from", format!("Überschneidet sich mit {a} bis {b}.")));
            }
        }
        let (f, t) = (ip::to_bytes(from).to_vec(), ip::to_bytes(to).to_vec());
        let color = i64::from(r.color.unwrap_or(0));
        let rid: Option<i64> = match id {
            Some(id) => sqlx::query_scalar("UPDATE ip_range SET ip_from=?, ip_to=?, type=?, label=?, color=? WHERE id=? AND network_id=? RETURNING id").bind(f).bind(t).bind(&r.kind).bind(label).bind(color).bind(id).bind(net).fetch_optional(&mut *tx).await?,
            None => sqlx::query_scalar("INSERT INTO ip_range (ip_from, ip_to, type, label, color, network_id) VALUES (?,?,?,?,?,?) RETURNING id").bind(f).bind(t).bind(&r.kind).bind(label).bind(color).bind(net).fetch_optional(&mut *tx).await?,
        };
        let rid = rid.ok_or(Error::NotFound)?;
        let show = if from == to { from.to_string() } else { format!("{from} bis {to}") };
        note(&mut tx, Note { entity: None, subject: &name, kind: "network", field: Some(&r.kind), old: None, new: Some(&show), op: None }).await?;
        tx.commit().await?;
        self.touched();
        Ok(rid)
    }

    pub async fn delete_range(&self, net: i64, id: i64) -> Result<()> {
        let _w = self.writer.lock().await;
        let mut tx = self.pool().await.begin().await?;
        let row = sqlx::query("SELECT n.name, r.type, r.ip_from, r.ip_to FROM ip_range r JOIN network n ON n.id = r.network_id WHERE r.id = ? AND n.id = ?").bind(id).bind(net).fetch_optional(&mut *tx).await?.ok_or(Error::NotFound)?;
        let (name, kind): (String, String) = (row.get(0), row.get(1));
        let show = match (ip::from_bytes(row.get(2)), ip::from_bytes(row.get(3))) {
            (Some(a), Some(b)) if a != b => format!("{a} bis {b}"),
            (Some(a), _) => a.to_string(),
            _ => String::new(),
        };
        one(sqlx::query("DELETE FROM ip_range WHERE id = ?").bind(id).execute(&mut *tx).await?.rows_affected())?;
        note(&mut tx, Note { entity: None, subject: &name, kind: "network", field: Some(&kind), old: Some(&show), new: None, op: None }).await?;
        tx.commit().await?;
        self.touched();
        Ok(())
    }
}
