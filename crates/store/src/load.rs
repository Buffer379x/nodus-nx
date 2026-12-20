use crate::{now, Result};
use nodus_core::{combine, ip, mac, Address, Category, CustomField, Entity, Interface, Inventory, Network, Range};
use sqlx::{Row, SqliteConnection, SqlitePool};
use std::collections::HashMap;

/// Nicht mehr gesehene Geräte heißen nach dieser Zeit „nicht beobachtet“.
const UNSEEN_MS: i64 = 30 * 24 * 3_600_000;

/// Liest den ganzen Bestand in einer Transaktion, also als ein Stand.
pub async fn read(pool: &SqlitePool) -> Result<Inventory> {
    let mut tx = pool.begin().await?;
    inventory(&mut tx).await
}

pub async fn inventory(c: &mut SqliteConnection) -> Result<Inventory> {
    let at = now();

    let named = |r: &sqlx::sqlite::SqliteRow| Category { id: r.get(0), name: r.get(1), color: None };
    let categories = sqlx::query("SELECT id, name FROM category ORDER BY name COLLATE NOCASE").fetch_all(&mut *c).await?.iter().map(named).collect();
    let tags = sqlx::query("SELECT id, name, color FROM tag ORDER BY name COLLATE NOCASE")
        .fetch_all(&mut *c)
        .await?
        .iter()
        .map(|r| Category { id: r.get(0), name: r.get(1), color: r.get::<Option<i64>, _>(2).and_then(|v| u8::try_from(v).ok()) })
        .collect();
    let fields = sqlx::query("SELECT id, name, type, options FROM custom_field ORDER BY id")
        .fetch_all(&mut *c)
        .await?
        .iter()
        .map(|r| CustomField { id: r.get(0), name: r.get(1), kind: r.get(2), options: serde_json::from_str(r.get(3)).unwrap_or_default() })
        .collect();

    let mut ranges: HashMap<i64, Vec<Range>> = HashMap::new();
    for r in sqlx::query("SELECT network_id, id, ip_from, ip_to, type, label, color FROM ip_range ORDER BY ip_from, ip_to").fetch_all(&mut *c).await? {
        if let (Some(from), Some(to)) = (ip::from_bytes(r.get(2)), ip::from_bytes(r.get(3))) {
            let color = r.get::<Option<i64>, _>(6).and_then(|v| u8::try_from(v).ok());
            ranges.entry(r.get(0)).or_default().push(Range { id: r.get(1), from, to, kind: r.get(4), label: r.get(5), color });
        }
    }
    let networks = sqlx::query("SELECT id, routing_domain, cidr, vlan, name, description, gateway, origin FROM network")
        .fetch_all(&mut *c)
        .await?
        .iter()
        .filter_map(|r| {
            let id: i64 = r.get(0);
            Some(Network {
                id,
                domain: r.get(1),
                cidr: r.get::<&str, _>(2).parse().ok()?,
                vlan: r.get(3),
                name: r.get(4),
                description: r.get(5),
                gateway: r.get::<Option<&str>, _>(6).and_then(|g| g.parse().ok()),
                origin: r.get(7),
                ranges: ranges.remove(&id).unwrap_or_default(),
            })
        })
        .collect();

    let mut interfaces = interfaces(c, None).await?;
    let mut sources: HashMap<i64, Vec<String>> = HashMap::new();
    for r in sqlx::query("SELECT DISTINCT entity_id, source FROM source_record WHERE entity_id IS NOT NULL").fetch_all(&mut *c).await? {
        sources.entry(r.get(0)).or_default().push(r.get(1));
    }
    let mut manual: HashMap<i64, Vec<String>> = HashMap::new();
    for r in sqlx::query("SELECT entity_id, field FROM field_override ORDER BY field").fetch_all(&mut *c).await? {
        manual.entry(r.get(0)).or_default().push(r.get(1));
    }
    let mut entity_tags: HashMap<i64, Vec<i64>> = HashMap::new();
    for r in sqlx::query("SELECT entity_id, tag_id FROM entity_tag").fetch_all(&mut *c).await? {
        entity_tags.entry(r.get(0)).or_default().push(r.get(1));
    }
    let mut custom: HashMap<i64, std::collections::BTreeMap<i64, String>> = HashMap::new();
    for r in sqlx::query("SELECT entity_id, field_id, value FROM custom_value").fetch_all(&mut *c).await? {
        custom.entry(r.get(0)).or_default().insert(r.get(1), r.get(2));
    }

    let entities = sqlx::query(
        "SELECT id, kind, name, category_id, host_id, hostname, vendor, model, os, location, description, url, image, netmode, ports, \
         status, first_seen, last_seen, created_at, archived_at, \
         bay, disk_media, disk_size, disk_rpm, disk_cache, disk_interface, disk_serial, disk_firmware, disk_fw_update, disk_made, disk_bought \
         FROM entity WHERE merged_into IS NULL ORDER BY id",
    )
    .fetch_all(&mut *c)
    .await?
    .iter()
    .map(|r| {
        let id: i64 = r.get(0);
        let mut src = sources.remove(&id).unwrap_or_default();
        let set = manual.remove(&id).unwrap_or_default();
        let overridden = if src.is_empty() { vec![] } else { set.clone() };
        if !set.is_empty() || src.is_empty() {
            src.push("manual".into());
        }
        let (manual, sync) = interfaces.remove(&id).unwrap_or_default().into_iter().partition(|i| i.origin == "manual");
        let mut status: String = r.get(15);
        if status == "offline" && r.get::<Option<i64>, _>(17).is_some_and(|t| at - t > UNSEEN_MS) {
            status = "unseen".into();
        }
        Entity {
            id,
            kind: r.get(1),
            name: r.get(2),
            category: r.get(3),
            host: r.get(4),
            hostname: r.get(5),
            vendor: r.get(6),
            model: r.get(7),
            os: r.get(8),
            location: r.get(9),
            description: r.get(10),
            url: r.get(11),
            image: r.get(12),
            netmode: r.get(13),
            ports: r.get(14),
            bay: r.get(20),
            disk_media: r.get(21),
            disk_size: r.get(22),
            disk_rpm: r.get(23),
            disk_cache: r.get(24),
            disk_interface: r.get(25),
            disk_serial: r.get(26),
            disk_firmware: r.get(27),
            disk_fw_update: r.get(28),
            disk_made: r.get(29),
            disk_bought: r.get(30),
            status,
            first_seen: r.get(16),
            last_seen: r.get(17),
            created_at: r.get(18),
            archived_at: r.get(19),
            sources: src,
            overridden,
            tags: entity_tags.remove(&id).unwrap_or_default(),
            custom: custom.remove(&id).unwrap_or_default(),
            interfaces: combine(manual, sync),
        }
    })
    .collect();

    let longest: i64 = sqlx::query_scalar("SELECT COALESCE(MAX(interval_min), 5) FROM integration WHERE enabled = 1").fetch_one(&mut *c).await?;
    Ok(Inventory::new(entities, networks, categories, tags, fields, nodus_core::conflict_window(longest), crate::now()))
}

/// Schnittstellen mit Adressen, aller Einträge oder eines einzelnen.
pub async fn interfaces(c: &mut SqliteConnection, entity: Option<i64>) -> Result<HashMap<i64, Vec<Interface>>> {
    let mut addresses: HashMap<i64, Vec<Address>> = HashMap::new();
    // Fehlt der Datensatz schon im letzten vollständigen Lauf, ist die Adresse nur noch zuletzt gesehen, auch während der Geduld vor dem Verschwinden.
    for r in sqlx::query(
        "SELECT a.interface_id, a.id, a.network_id, a.network_auto, a.ip, a.scope, a.assignment, \
         CASE WHEN a.state = 'observed' AND s.missed > 0 THEN 'historical' ELSE a.state END, a.first_seen, a.last_seen, s.source FROM address a LEFT JOIN source_record s ON s.id = a.record_id \
         WHERE ?1 IS NULL OR a.interface_id IN (SELECT id FROM interface WHERE entity_id = ?1) ORDER BY a.id",
    )
    .bind(entity)
    .fetch_all(&mut *c)
    .await?
    {
        if let Some(ip) = ip::from_bytes(r.get(4)) {
            addresses.entry(r.get(0)).or_default().push(Address {
                id: r.get(1),
                ip,
                network: r.get(2),
                network_auto: r.get(3),
                scope: r.get(5),
                assignment: r.get(6),
                state: r.get(7),
                origin: "manual".into(),
                deviates: false,
                source: r.get(10),
                first_seen: r.get(8),
                last_seen: r.get(9),
            });
        }
    }
    let mut interfaces: HashMap<i64, Vec<Interface>> = HashMap::new();
    for r in sqlx::query("SELECT entity_id, id, name, mac, medium, uplink_entity_id, uplink_detail, origin, present FROM interface WHERE ?1 IS NULL OR entity_id = ?1 ORDER BY position, id").bind(entity).fetch_all(&mut *c).await? {
        let id: i64 = r.get(1);
        let m: Option<String> = r.get(3);
        let origin: String = r.get(7);
        let mut list = addresses.remove(&id).unwrap_or_default();
        list.iter_mut().for_each(|a| a.origin.clone_from(&origin));
        interfaces.entry(r.get(0)).or_default().push(Interface {
            id,
            name: r.get(2),
            mac_class: m.as_deref().map(mac::class),
            mac: m,
            medium: r.get(4),
            uplink: r.get(5),
            uplink_detail: r.get(6),
            reported: origin == "sync" && r.get::<bool, _>(8),
            origin,
            addresses: list,
        });
    }
    Ok(interfaces)
}
