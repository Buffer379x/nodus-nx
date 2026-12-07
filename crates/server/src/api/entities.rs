use super::overview::{entity_ref, Ref};
use crate::{
    error::{ApiError, ApiResult},
    Shared,
};
use axum::{
    extract::{Path, Query, State},
    http::StatusCode,
    Json,
};
use nodus_core::{filter, ip, text, Entity, Id, Inventory};
use nodus_store::{now, Bulk, ChangeQuery, EntityInput};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{collections::{BTreeMap, HashMap}, net::IpAddr};

/// Eine Zeile der Liste.
#[derive(Serialize)]
pub struct Row<'a> {
    id: Id,
    name: &'a str,
    kind: &'a str,
    ip: Option<IpAddr>,
    more: usize,
    network: Option<Id>,
    vlan: Option<i64>,
    status: &'a str,
    status_name: &'static str,
    sources: &'a [String],
    host: Option<Id>,
    host_name: Option<&'a str>,
    up: Option<String>,
    category: Option<Id>,
    location: Option<&'a str>,
    seen: Option<i64>,
    mac: Option<&'a str>,
    detail: Option<String>,
    url: Option<&'a str>,
    tags: &'a [Id],
    flags: Vec<&'static str>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    custom: &'a BTreeMap<Id, String>,
    archived: bool,
}

pub fn uplink(inv: &Inventory, e: &Entity) -> Option<String> {
    if let Some(h) = e.host.and_then(|h| inv.entity(h)) {
        return Some(match &e.netmode {
            Some(m) => format!("{}, {m}", h.name),
            None => h.name.clone(),
        });
    }
    let i = e.interfaces.iter().find(|i| i.uplink.is_some() || i.uplink_detail.is_some())?;
    let parts: Vec<&str> = i.uplink.and_then(|u| inv.entity(u)).map(|u| u.name.as_str()).into_iter().chain(i.uplink_detail.as_deref()).collect();
    Some(parts.join(" / "))
}

pub fn row<'a>(inv: &'a Inventory, e: &'a Entity, now: i64) -> Row<'a> {
    let a = e.main_address();
    let net = e.addresses().find_map(|a| a.network).or_else(|| a.and_then(|a| a.network)).and_then(|n| inv.network(n));
    let model = [e.vendor.as_deref(), e.model.as_deref()].into_iter().flatten().collect::<Vec<_>>().join(" ");
    Row {
        id: e.id,
        name: &e.name,
        kind: &e.kind,
        ip: a.map(|a| a.ip),
        more: e.addresses().count().saturating_sub(1),
        network: net.map(|n| n.id),
        vlan: net.and_then(|n| n.vlan),
        status: if e.archived_at.is_some() { "archived" } else { &e.status },
        status_name: e.status_name(),
        sources: &e.sources,
        host: e.host,
        host_name: e.host.and_then(|h| inv.entity(h)).map(|h| h.name.as_str()),
        up: uplink(inv, e),
        category: e.category,
        location: e.location.as_deref(),
        seen: e.last_seen,
        mac: e.interfaces.iter().find_map(|i| i.mac.as_deref()),
        detail: e.image.clone().or((!model.is_empty()).then_some(model)),
        url: e.url.as_deref(),
        tags: &e.tags,
        flags: filter::FLAGS.iter().copied().filter(|f| filter::flag(inv, e, f, now)).collect(),
        custom: &e.custom,
        archived: e.archived_at.is_some(),
    }
}

#[derive(Deserialize, Default)]
pub struct ListQuery {
    #[serde(default)]
    pub q: String,
    #[serde(default)]
    pub sort: String,
    #[serde(default)]
    pub desc: bool,
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub offset: usize,
    pub limit: Option<usize>,
}

/// Sortierschlüssel einer Spalte. Leere Werte stehen immer hinten.
fn key(inv: &Inventory, e: &Entity, col: &str) -> Option<String> {
    let t = |s: Option<&str>| s.filter(|s| !s.is_empty()).map(text::sort_key);
    match col {
        "ip" => e.main_address().map(|a| {
            let (v6, n) = ip::order(a.ip);
            format!("{}{n:039}", v6 as u8)
        }),
        "vlan" => e.addresses().filter_map(|a| inv.network(a.network?)?.vlan).next().map(|v| format!("{v:05}")),
        "network" => e.addresses().find_map(|a| a.network).and_then(|n| inv.networks.iter().position(|x| x.id == n)).map(|p| format!("{p:05}")),
        "kind" => t(Some(nodus_core::kind_name(&e.kind))),
        "status" => t(Some(e.status_name())),
        "source" => Some(nodus_core::SOURCES.iter().map(|s| if e.sources.iter().any(|x| x == s.0) { '0' } else { '1' }).collect()),
        "host" => t(e.host.and_then(|h| inv.entity(h)).map(|h| h.name.as_str())),
        "up" => t(uplink(inv, e).as_deref()),
        "category" => t(inv.category_name(e.category)),
        "location" => t(e.location.as_deref()),
        "seen" => e.last_seen.map(|s| format!("{:020}", i64::MAX - s)),
        "mac" => e.interfaces.iter().find_map(|i| i.mac.clone()),
        "detail" => t(e.image.as_deref().or(e.vendor.as_deref()).or(e.model.as_deref())),
        _ => match col.strip_prefix("feld-").and_then(|id| id.parse::<Id>().ok()) {
            Some(id) => e.custom.get(&id).and_then(|v| t(Some(v))),
            None => t(Some(&e.name)),
        },
    }
}

/// Treffer eines Filters in der gewünschten Reihenfolge.
pub fn select<'a>(inv: &'a Inventory, q: &ListQuery, now: i64) -> (Vec<&'a Entity>, Vec<String>) {
    let p = filter::parse(&q.q);
    let archived = filter::wants_archived(&p);
    let mut hits: Vec<&Entity> = inv.entities.iter().filter(|e| (archived || e.archived_at.is_none()) && filter::matches(inv, e, &p, now)).collect();
    let cache: HashMap<Id, [Option<String>; 3]> = hits
        .iter()
        .map(|e| {
            let g = if q.group.is_empty() { None } else { key(inv, e, &q.group) };
            (e.id, [g, key(inv, e, &q.sort), key(inv, e, "name")])
        })
        .collect();
    let cmp = |a: &Option<String>, b: &Option<String>| match (a, b) {
        (Some(a), Some(b)) => a.cmp(b),
        (a, b) => b.is_some().cmp(&a.is_some()),
    };
    hits.sort_by(|a, b| {
        let (x, y) = (&cache[&a.id], &cache[&b.id]);
        let mut main = cmp(&x[1], &y[1]);
        if q.desc && x[1].is_some() && y[1].is_some() {
            main = main.reverse();
        }
        cmp(&x[0], &y[0]).then(main).then_with(|| cmp(&x[2], &y[2])).then(a.id.cmp(&b.id))
    });
    (hits, p.unknown)
}

pub async fn list(State(app): State<Shared>, Query(q): Query<ListQuery>) -> ApiResult<Json<Value>> {
    let inv = app.store.inventory().await?;
    let now = now();
    let (hits, unknown) = select(&inv, &q, now);
    let limit = q.limit.unwrap_or(1000).clamp(1, 1000);
    let rows: Vec<Row> = hits.iter().skip(q.offset).take(limit).map(|e| row(&inv, e, now)).collect();
    Ok(Json(json!({"total": hits.len(), "all": inv.entities.iter().filter(|e| e.archived_at.is_none()).count(), "unknown": unknown, "rows": rows})))
}

#[derive(Deserialize)]
pub struct SuggestQuery {
    key: String,
    #[serde(default)]
    q: String,
}

/// Werte eines Schlüssels mit Anzahl innerhalb des übrigen Filters.
pub async fn suggest(State(app): State<Shared>, Query(s): Query<SuggestQuery>) -> ApiResult<Json<Value>> {
    let inv = app.store.inventory().await?;
    let now = now();
    let p = filter::parse(&s.q);
    let key = text::fold(&s.key);
    let mut tally: HashMap<String, usize> = HashMap::new();
    for e in inv.entities.iter().filter(|e| filter::matches(&inv, e, &p, now)) {
        let mut v = filter::values(&inv, e, &key, now);
        v.sort_unstable();
        v.dedup();
        v.into_iter().for_each(|x| *tally.entry(x).or_default() += 1);
    }
    let mut list: Vec<(String, usize)> = tally.into_iter().collect();
    list.sort_by_key(|x| text::sort_key(&x.0));
    let out: Vec<Value> = list
        .into_iter()
        .take(200)
        .map(|(v, n)| {
            let name = if key == "vlan" { inv.networks.iter().find(|x| x.vlan.is_some_and(|y| y.to_string() == v)).map(|x| x.name.as_str()) } else { None };
            json!({"value": v, "count": n, "name": name})
        })
        .collect();
    Ok(Json(json!(out)))
}

pub async fn create(State(app): State<Shared>, Json(b): Json<EntityInput>) -> ApiResult<(StatusCode, Json<Value>)> {
    Ok((StatusCode::CREATED, Json(json!({"id": app.store.create_entity(b).await?}))))
}

pub async fn detail(State(app): State<Shared>, Path(id): Path<Id>) -> ApiResult<Json<Value>> {
    let inv = app.store.inventory().await?;
    let e = inv.entity(id).ok_or_else(ApiError::not_found)?;
    let now = now();
    let sorted = |mut v: Vec<&Entity>| -> Vec<Ref> {
        v.sort_by_key(|e| text::sort_key(&e.name));
        v.into_iter().map(|e| entity_ref(&inv, e)).collect()
    };
    let attached: Vec<Value> = inv
        .entities
        .iter()
        .flat_map(|x| x.interfaces.iter().filter(|i| i.uplink == Some(id)).map(move |i| (x, i)))
        .map(|(x, i)| json!({"entity": entity_ref(&inv, x), "detail": i.uplink_detail, "medium": i.medium}))
        .collect();
    let uplinks: HashMap<Id, Ref> = e.interfaces.iter().filter_map(|i| inv.entity(i.uplink?)).map(|u| (u.id, entity_ref(&inv, u))).collect();
    let conflicts: Vec<Value> = inv
        .conflicts()
        .iter()
        .filter(|c| c.entities.contains(&id))
        .map(|c| json!({"ip": c.ip, "network": c.network, "error": c.is_error(), "reason": c.reason, "others": c.entities.iter().filter(|x| **x != id).filter_map(|x| inv.entity(*x)).map(|x| entity_ref(&inv, x)).collect::<Vec<_>>()}))
        .collect();
    let children = sorted(inv.children(id).filter(|c| c.archived_at.is_none()).collect());
    let changes = app.store.changes(ChangeQuery { entity: Some(id), with_children: !children.is_empty(), limit: Some(50), ..Default::default() }).await?;
    Ok(Json(json!({
        "entity": e,
        "row": row(&inv, e, now),
        "fields": app.store.fields(id).await?,
        "host": e.host.and_then(|h| inv.entity(h)).map(|h| entity_ref(&inv, h)),
        "children": children,
        "attached": attached,
        "uplinks": uplinks,
        "conflicts": conflicts,
        "changes": changes,
        "documented": app.store.documented(id).await?,
        "links": app.store.links(id).await?,
        "pages": super::modules::visible_pages(&app).await?.iter().filter(|p| p.entities().contains(&id)).map(|p| json!({"id": p.id, "title": p.title, "updated_at": p.updated_at})).collect::<Vec<_>>(),
        "jobs": super::jobs::visible(&app).await?.iter().filter(|j| j.entities.contains(&id)).map(|j| super::jobs::view(&inv, j)).collect::<Vec<_>>(),
    })))
}

/// Alles einer Art auf einem Host, mit den Angaben für die Übersicht.
pub async fn group(State(app): State<Shared>, Path((id, kind)): Path<(Id, String)>) -> ApiResult<Json<Value>> {
    let inv = app.store.inventory().await?;
    let host = inv.entity(id).ok_or_else(ApiError::not_found)?;
    let fits: fn(&str, &str) -> bool = match kind.as_str() {
        "container" | "vm" | "disk" => |a, b| a == b,
        "weitere" => |a, _| !matches!(a, "container" | "vm" | "disk"),
        _ => return Err(ApiError::not_found()),
    };
    let l = inv.children(id).filter(|c| c.archived_at.is_none() && fits(&c.kind, &kind)).collect();
    Ok(Json(json!({"host": entity_ref(&inv, host), "items": items(&app, &inv, l).await?})))
}

/// Alle einer Art, über alle Hosts.
pub async fn group_all(State(app): State<Shared>, Path(kind): Path<String>) -> ApiResult<Json<Value>> {
    if kind != "disk" {
        return Err(ApiError::not_found());
    }
    let inv = app.store.inventory().await?;
    let l = inv.entities.iter().filter(|e| e.archived_at.is_none() && e.kind == kind).collect();
    Ok(Json(json!({"host": null, "items": items(&app, &inv, l).await?})))
}

async fn items(app: &Shared, inv: &Inventory, mut l: Vec<&Entity>) -> ApiResult<Vec<Value>> {
    l.sort_by_key(|e| text::sort_key(&e.name));
    let (extras, now) = (app.store.extras().await?, now());
    Ok(l.into_iter().map(|e| json!({"entity": e, "row": row(inv, e, now), "extra": extras.get(&e.id).cloned().unwrap_or_default()})).collect())
}

pub async fn update(State(app): State<Shared>, Path(id): Path<Id>, Json(b): Json<EntityInput>) -> ApiResult<StatusCode> {
    app.store.update_entity(id, b).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn remove(State(app): State<Shared>, Path(id): Path<Id>) -> ApiResult<StatusCode> {
    app.store.delete_entity(id).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn bulk(State(app): State<Shared>, Json(b): Json<Bulk>) -> ApiResult<Json<Value>> {
    let n = b.ids.len();
    Ok(Json(json!({"operation": app.store.bulk(b).await?, "count": n})))
}

pub async fn undo(State(app): State<Shared>, Path(id): Path<Id>) -> ApiResult<StatusCode> {
    app.store.undo(id).await?;
    Ok(StatusCode::NO_CONTENT)
}
