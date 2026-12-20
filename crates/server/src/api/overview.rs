use crate::{
    auth::Me,
    error::{ApiError, ApiResult},
    Shared,
};
use axum::{
    extract::{Path, Query, State},
    response::sse::{Event, KeepAlive, Sse},
    Extension, Json,
};
use futures_util::{Stream, StreamExt};
use nodus_core::{
    filter,
    occupancy::{self, Cell},
    text, Entity, Id, Inventory, KINDS, SOURCES,
};
use nodus_store::{now, ChangeQuery};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{convert::Infallible, net::IpAddr};
use tokio_stream::wrappers::BroadcastStream;

/// Kurzform eines Eintrags.
#[derive(Serialize)]
pub struct Ref {
    id: Id,
    name: String,
    kind: String,
    status: String,
    status_name: &'static str,
    archived: bool,
    ip: Option<IpAddr>,
    sources: Vec<String>,
}

pub fn entity_ref(_inv: &Inventory, e: &Entity) -> Ref {
    Ref {
        id: e.id,
        name: e.name.clone(),
        kind: e.kind.clone(),
        status: e.status.clone(),
        status_name: e.status_name(),
        archived: e.archived_at.is_some(),
        ip: e.main_address().map(|a| a.ip),
        sources: e.sources.clone(),
    }
}

/// Meldet jede Änderung, damit die Oberfläche nicht abfragen muss.
pub async fn events(State(app): State<Shared>) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let first = futures_util::stream::iter([app.store.revision()]);
    let mut stop = app.shutdown.clone();
    let rest = BroadcastStream::new(app.store.subscribe()).filter_map(|r| async { r.ok() });
    let s = first.chain(rest).map(|r| Ok(Event::default().event("revision").data(r.to_string())));
    let s = s.take_until(async move {
        let _ = stop.wait_for(|s| *s).await;
    });
    Sse::new(s).keep_alive(KeepAlive::default())
}

/// Optionale Module. `available` heißt: in dieser Version enthalten.
const MODULES: [(&str, &str); 3] = [("backup", "1.1"), ("disks", "1.1"), ("pages", "1.2")];

pub fn module_exists(id: &str) -> bool {
    MODULES.iter().any(|m| m.0 == id)
}

/// Module, die diese Version wirklich enthält.
pub fn module_available(id: &str) -> bool {
    module_exists(id)
}

/// Vorhanden und eingeschaltet.
pub async fn module_on(app: &Shared, id: &str) -> ApiResult<bool> {
    Ok(module_available(id) && app.store.modules().await?.get(id).copied().unwrap_or(false))
}

/// Alles, was Auswahllisten und Einstellungen brauchen.
pub async fn meta(State(app): State<Shared>, Extension(me): Extension<Me>) -> ApiResult<Json<Value>> {
    let inv = app.store.inventory().await?;
    let on = app.store.modules().await?;
    let modules: Vec<Value> = MODULES.iter().map(|(id, v)| json!({"id": id, "version": v, "available": module_available(id), "enabled": module_available(id) && on.get(*id).copied().unwrap_or(false)})).collect();
    let count = |f: &dyn Fn(&Entity) -> bool| inv.entities.iter().filter(|e| f(e)).count();
    let labels = |l: &[nodus_core::Category], f: &dyn Fn(&Entity, Id) -> bool| l.iter().map(|c| json!({"id": c.id, "name": c.name, "color": c.color, "count": count(&|e| f(e, c.id))})).collect::<Vec<_>>();
    Ok(Json(json!({
        "user": me.name,
        "revision": app.store.revision(),
        "kinds": KINDS.iter().map(|k| json!({"id": k.0, "name": k.1})).collect::<Vec<_>>(),
        "sources": SOURCES.iter().map(|k| json!({"id": k.0, "name": k.1})).collect::<Vec<_>>(),
        "keys": filter::KEYS.iter().map(|k| json!({"key": k.0, "text": k.1, "free": k.2})).collect::<Vec<_>>(),
        "categories": labels(&inv.categories, &|e, id| e.category == Some(id)),
        "tags": labels(&inv.tags, &|e, id| e.tags.contains(&id)),
        "fields": inv.fields.iter().map(|f| json!({"id": f.id, "name": f.name, "type": f.kind, "options": f.options, "count": count(&|e| e.custom.contains_key(&f.id))})).collect::<Vec<_>>(),
        "networks": inv.networks,
        "views": app.store.views().await?,
        "modules": modules,
        "settings": app.store.settings().await?,
        "database": app.store.size().await,
        "version": env!("CARGO_PKG_VERSION"),
    })))
}

fn is_host(inv: &Inventory, e: &Entity) -> bool {
    e.archived_at.is_none() && (e.kind == "server" || inv.children(e.id).next().is_some())
}

fn hosts(inv: &Inventory) -> Vec<&Entity> {
    let mut v: Vec<&Entity> = inv.entities.iter().filter(|e| is_host(inv, e)).collect();
    v.sort_by_key(|e| text::sort_key(&e.name));
    v
}

fn guests(inv: &Inventory, id: Id) -> [(usize, usize); 3] {
    ["container", "vm", "disk"].map(|k| {
        let l: Vec<_> = inv.children(id).filter(|c| c.kind == k && c.archived_at.is_none()).collect();
        (l.iter().filter(|c| c.status == "online").count(), l.len())
    })
}

/// Navigation ohne die Inhalte der Netze und Hosts, die folgen beim Aufklappen.
pub async fn tree(State(app): State<Shared>) -> ApiResult<Json<Value>> {
    let inv = app.store.inventory().await?;
    let now = now();
    let views: Vec<Value> = app
        .store
        .views()
        .await?
        .iter()
        .map(|v| {
            let p = filter::parse(v.config["q"].as_str().unwrap_or(""));
            let arch = filter::wants_archived(&p);
            json!({"id": v.id, "name": v.name, "count": inv.entities.iter().filter(|e| (arch || e.archived_at.is_none()) && filter::matches(&inv, e, &p, now)).count()})
        })
        .collect();
    let networks: Vec<Value> = inv
        .networks
        .iter()
        .map(|n| {
            let conflicts = inv.conflicts().iter().filter(|c| c.network == n.id).count();
            let err = inv.conflicts().iter().any(|c| c.network == n.id && c.is_error());
            json!({"id": n.id, "name": n.name, "vlan": n.vlan, "cidr": n.cidr, "v6": !n.cidr.is_v4(), "count": inv.member_count(n.id), "conflict": err, "review": conflicts})
        })
        .collect();
    let hosts: Vec<Value> = hosts(&inv)
        .into_iter()
        .map(|h| {
            let mut v = json!({"entity": entity_ref(&inv, h)});
            let others = inv.children(h.id).filter(|c| c.archived_at.is_none() && !matches!(c.kind.as_str(), "container" | "vm" | "disk")).count();
            let [ct, vm, disk] = guests(&inv, h.id);
            v["container"] = json!(ct.1);
            v["vm"] = json!(vm.1);
            v["disk"] = json!(disk.1);
            v["other"] = json!(others);
            v
        })
        .collect();
    let jobs = super::jobs::visible(&app).await?;
    Ok(Json(json!({
        "jobs": jobs.iter().filter(|j| j.present).count(),
        "pages": super::modules::visible_pages(&app).await?.iter().map(|p| json!({"id": p.id, "title": p.title})).collect::<Vec<_>>(),
        "jobs_failed": jobs.iter().filter(|j| j.failed()).count(),
        "disks": inv.entities.iter().filter(|e| e.archived_at.is_none() && e.kind == "disk").count(),
        "smart_tests": super::modules::smart_test_count(&app).await?,
        "entities": inv.entities.iter().filter(|e| e.archived_at.is_none()).count(),
        "archived": inv.entities.iter().filter(|e| e.archived_at.is_some()).count(),
        "review": inv.conflicts().len() + app.store.open_cases().await?.len() + broken(&app).await?.len(),
        "views": views, "networks": networks, "hosts": hosts,
    })))
}

pub async fn branch(State(app): State<Shared>, Path((kind, id)): Path<(String, Id)>) -> ApiResult<Json<Value>> {
    let inv = app.store.inventory().await?;
    let mut out: Vec<Value> = vec![];
    match kind.as_str() {
        "network" => {
            inv.network(id).ok_or_else(ApiError::not_found)?;
            out.extend(inv.members(id).into_iter().take(500).map(|(e, _, a)| json!({"entity": entity_ref(&inv, e), "ip": a.ip})));
        }
        "host" => {
            inv.entity(id).ok_or_else(ApiError::not_found)?;
            let mut v: Vec<&Entity> = inv.children(id).filter(|c| c.archived_at.is_none()).collect();
            v.sort_by_key(|e| text::sort_key(&e.name));
            out.extend(v.into_iter().map(|e| json!({"entity": entity_ref(&inv, e)})));
        }
        _ => return Err(ApiError::not_found()),
    }
    Ok(Json(json!(out)))
}

/// 64 Abschnitte: höchste Aussage je Abschnitt.
fn strip(cells: &[Cell]) -> String {
    let step = cells.len().div_ceil(64).max(1);
    cells
        .chunks(step)
        .map(|c| {
            let has = |x: Cell| c.contains(&x);
            if has(Cell::Conflict) {
                'c'
            } else if has(Cell::Observed) || has(Cell::Gateway) {
                'o'
            } else if has(Cell::Documented) {
                'd'
            } else if has(Cell::Reserved) || has(Cell::Dhcp) {
                'p'
            } else {
                'u'
            }
        })
        .collect()
}

pub async fn report(State(app): State<Shared>) -> ApiResult<Json<Value>> {
    let inv = app.store.inventory().await?;
    let live: Vec<&Entity> = inv.entities.iter().filter(|e| e.archived_at.is_none()).collect();
    let networks: Vec<Value> = inv
        .networks
        .iter()
        .map(|n| {
            let m = inv.members(n.id);
            let cells = occupancy::map(&inv, n);
            let obs = m.iter().filter(|x| x.2.state == "observed").count();
            json!({"id": n.id, "name": n.name, "vlan": n.vlan, "cidr": n.cidr, "observed": obs, "documented": m.len() - obs,
                "pool": cells.iter().filter(|c| **c == Cell::Dhcp).count(), "strip": strip(&cells), "step": cells.len().div_ceil(64).max(1)})
        })
        .collect();
    let mut cats: Vec<Value> = inv
        .categories
        .iter()
        .map(|c| (Some(c.id), c.name.as_str()))
        .chain([(None, "ohne")])
        .map(|(id, name)| {
            let l: Vec<_> = live.iter().filter(|e| e.category == id).collect();
            let on = l.iter().filter(|e| e.status == "online").count();
            json!({"name": name, "total": l.len(), "online": on})
        })
        .filter(|c| c["total"] != 0)
        .collect();
    cats.sort_by_key(|c| std::cmp::Reverse(c["total"].as_u64()));
    let hosts: Vec<Value> = hosts(&inv)
        .into_iter()
        .map(|h| {
            let [ct, vm, disk] = guests(&inv, h.id);
            json!({"entity": entity_ref(&inv, h), "os": h.os, "container": ct, "vm": vm, "disk": disk.1})
        })
        .collect();
    let open = live.iter().filter(|e| e.kind == "unknown").count();
    let lost = live.iter().flat_map(|e| e.addresses()).filter(|a| a.network.is_none() && a.scope != "docker_internal").count();
    Ok(Json(json!({
        "at": now(),
        "total": live.len(),
        "archived": inv.entities.len() - live.len(),
        "online": live.iter().filter(|e| e.status == "online").count(),
        "documented": live.iter().filter(|e| e.is_documented_only()).count(),
        "unclassified": open,
        "without_network": lost,
        "conflicts": conflict_list(&inv),
        "cases": app.store.open_cases().await?.len(),
        "broken": broken(&app).await?,
        "networks": networks, "categories": cats, "hosts": hosts,
        "jobs": super::jobs::visible(&app).await?.iter().map(|j| super::jobs::view(&inv, j)).collect::<Vec<_>>(),
        "changes": app.store.changes(ChangeQuery { limit: Some(1), ..Default::default() }).await?,
    })))
}

/// Anbindungen, die gerade nicht abgleichen.
async fn broken(app: &Shared) -> ApiResult<Vec<Value>> {
    let l = app.store.integrations().await?;
    Ok(l.iter().filter(|i| i.enabled && matches!(i.state.as_str(), "error" | "paused")).map(|i| json!({"id": i.id, "name": i.name, "kind": i.kind, "state": i.state, "message": i.message, "last_ok": i.last_ok})).collect())
}

/// Konflikte und Hinweise mit allen Ansprüchen: wer, mit welcher MAC, laut welcher Quelle, wann.
fn conflict_list(inv: &Inventory) -> Vec<Value> {
    inv.conflicts()
        .iter()
        .map(|c| {
            let claims: Vec<Value> = c
                .claims
                .iter()
                .filter_map(|x| Some((x, inv.entity(x.entity)?)))
                .map(|(x, e)| json!({"entity": entity_ref(inv, e), "mac": x.mac, "state": x.state, "source": x.source, "first": x.first_seen, "seen": x.last_seen, "involved": c.entities.contains(&x.entity)}))
                .collect();
            json!({"ip": c.ip, "network": c.network, "network_name": inv.network(c.network).map(|n| &n.name), "kind": c.kind, "error": c.is_error(), "reason": c.reason, "claims": claims})
        })
        .collect()
}

pub async fn review(State(app): State<Shared>) -> ApiResult<Json<Value>> {
    let inv = app.store.inventory().await?;
    let cases: Vec<Value> = app
        .store
        .open_cases()
        .await?
        .into_iter()
        .map(|c| {
            let side = |id: Option<Id>| id.and_then(|i| inv.entity(i)).map(|e| json!({"entity": entity_ref(&inv, e), "row": super::entities::row(&inv, e, now()), "macs": e.interfaces.iter().filter_map(|i| i.mac.as_deref()).collect::<Vec<_>>(), "ips": e.addresses().map(|a| a.ip).collect::<Vec<_>>()}));
            json!({"own": side(c.record_entity), "other": side(Some(c.entity)), "case": c})
        })
        .collect();
    Ok(Json(json!({"conflicts": conflict_list(&inv), "cases": cases, "broken": broken(&app).await?})))
}

#[derive(Deserialize)]
pub struct SearchQuery {
    q: String,
}

pub async fn search(State(app): State<Shared>, Query(s): Query<SearchQuery>) -> ApiResult<Json<Value>> {
    let inv = app.store.inventory().await?;
    let words: Vec<String> = text::fold(&s.q).split_whitespace().map(Into::into).collect();
    if words.is_empty() {
        return Ok(Json(json!({"entities": [], "networks": [], "jobs": [], "pages": []})));
    }
    let q = words.join(" ");
    let mut hits: Vec<(u8, &Entity)> = inv
        .entities
        .iter()
        .filter_map(|e| {
            let h = filter::haystack(&inv, e);
            if !words.iter().all(|w| h.contains(w)) {
                return None;
            }
            let name = text::fold(&e.name);
            let rank = if name == q { 0 } else if name.starts_with(&q) { 1 } else if name.contains(&q) { 2 } else { 3 };
            Some((rank + if e.archived_at.is_some() { 4 } else { 0 }, e))
        })
        .collect();
    hits.sort_by_key(|x| (x.0, text::sort_key(&x.1.name)));
    let networks: Vec<Value> = inv
        .networks
        .iter()
        .filter(|n| {
            let h = text::fold(&format!("{} {} {} {}", n.name, n.cidr, n.vlan.map(|v| format!("vlan {v}")).unwrap_or_default(), n.description.as_deref().unwrap_or("")));
            words.iter().all(|w| h.contains(w))
        })
        .take(10)
        .map(|n| json!({"id": n.id, "name": n.name, "cidr": n.cidr, "vlan": n.vlan}))
        .collect();
    let entities: Vec<Ref> = hits.into_iter().take(30).map(|x| entity_ref(&inv, x.1)).collect();
    let jobs: Vec<Value> = super::jobs::visible(&app).await?.iter().filter(|j| words.iter().all(|w| text::fold(j.name()).contains(w.as_str()))).take(10).map(|j| json!({"id": j.id, "name": j.name()})).collect();
    let mut hits: Vec<(bool, nodus_store::Page)> = super::modules::visible_pages(&app)
        .await?
        .into_iter()
        .filter_map(|p| {
            let title = text::fold(&p.title);
            let all = format!("{title} {}", text::fold(&p.body));
            words.iter().all(|w| all.contains(w.as_str())).then(|| (!words.iter().all(|w| title.contains(w.as_str())), p))
        })
        .collect();
    hits.sort_by_key(|h| h.0);
    let pages: Vec<Value> = hits.iter().take(10).map(|(_, p)| json!({"id": p.id, "title": p.title})).collect();
    Ok(Json(json!({"entities": entities, "networks": networks, "jobs": jobs, "pages": pages})))
}

pub async fn changes(State(app): State<Shared>, Query(q): Query<ChangeQuery>) -> ApiResult<Json<Value>> {
    Ok(Json(json!(app.store.changes(q).await?)))
}
