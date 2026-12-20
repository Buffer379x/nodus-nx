use crate::{api, config::Config, App, Shared};
use axum::{
    body::Body,
    extract::ConnectInfo,
    http::{header, Method, Request, Response, StatusCode},
    Router,
};
use http_body_util::BodyExt;
use nodus_adapters::Policy;
use nodus_store::{Store, Vault};
use serde_json::{json, Value};
use std::net::SocketAddr;
use tower::ServiceExt;

struct T {
    _dir: tempfile::TempDir,
    _stop: tokio::sync::watch::Sender<bool>,
    app: Shared,
    router: Router,
    cookie: String,
    token: String,
    from: &'static str,
}

impl T {
    async fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().to_string_lossy().into_owned();
        let config = Config::from(|k| match k {
            "NODUS_DATA_DIR" => Some(path.clone()),
            "NODUS_TRUSTED_PROXIES" => Some("10.77.0.9".into()),
            _ => None,
        })
        .unwrap();
        let (tx, rx) = tokio::sync::watch::channel(false);
        let app = App::new(Store::open(dir.path()).await.unwrap(), Vault::open(&dir.path().join("secret.key")).unwrap(), Policy::with_loopback(), config, rx);
        T { router: api::router(app.clone()), _dir: dir, _stop: tx, app, cookie: String::new(), token: String::new(), from: "10.77.0.2:5000" }
    }
    async fn signed_in() -> Self {
        let mut t = Self::new().await;
        let r = t.send(Method::POST, "/api/v1/setup", json!({"user": "ich", "password": "ein langes passwort"}), &[]).await;
        assert_eq!(r.status(), StatusCode::OK);
        t.adopt(r).await;
        t
    }
    async fn adopt(&mut self, r: Response<Body>) {
        let c = r.headers()[header::SET_COOKIE].to_str().unwrap().to_string();
        assert!(c.contains("HttpOnly") && c.contains("SameSite=Strict"), "{c}");
        self.cookie = c.split(';').next().unwrap().into();
        self.token = body(r).await["token"].as_str().unwrap().into();
    }
    async fn send(&self, m: Method, uri: &str, b: Value, headers: &[(&str, &str)]) -> Response<Body> {
        let mut q = Request::builder().method(m).uri(uri).header("host", "nodus:8420").header("content-type", "application/json");
        if !self.cookie.is_empty() && !headers.iter().any(|h| h.0 == "cookie") {
            q = q.header("cookie", &self.cookie);
        }
        if !self.token.is_empty() && !headers.iter().any(|h| h.0 == "x-nodus-token") {
            q = q.header("x-nodus-token", &self.token);
        }
        for (k, v) in headers {
            q = q.header(*k, *v);
        }
        let mut r = q.body(Body::from(b.to_string())).unwrap();
        r.extensions_mut().insert(ConnectInfo(self.from.parse::<SocketAddr>().unwrap()));
        self.router.clone().oneshot(r).await.unwrap()
    }
    async fn get(&self, uri: &str) -> Value {
        let r = self.send(Method::GET, uri, Value::Null, &[]).await;
        assert_eq!(r.status(), StatusCode::OK, "{uri}");
        body(r).await
    }
    async fn post(&self, uri: &str, b: Value) -> Value {
        let r = self.send(Method::POST, uri, b, &[]).await;
        assert!(r.status().is_success(), "{uri}: {}", body(r).await);
        body(r).await
    }
}

async fn body(r: Response<Body>) -> Value {
    let b = r.into_body().collect().await.unwrap().to_bytes();
    serde_json::from_slice(&b).unwrap_or(Value::Null)
}

#[tokio::test]
async fn everything_needs_login() {
    let t = T::new().await;
    for u in ["meta", "tree", "report", "entities", "entities/1", "networks/1", "changes", "backups", "sessions", "events", "search?q=a", "review", "integrations", "integrations/1/runs", "entities/1/merge?from=2", "entities/suggest?key=art"] {
        assert_eq!(t.send(Method::GET, &format!("/api/v1/{u}"), Value::Null, &[]).await.status(), StatusCode::UNAUTHORIZED, "{u}");
    }
    for u in ["entities", "entities/bulk", "networks", "backups", "backups/upload", "views", "integrations", "integrations/1/check", "integrations/1/sync", "entities/1/merge", "records/1/split", "cases/1", "logout", "password"] {
        assert_eq!(t.send(Method::POST, &format!("/api/v1/{u}"), json!({}), &[]).await.status(), StatusCode::UNAUTHORIZED, "{u}");
    }
    let b = t.get("/api/v1/boot").await;
    assert_eq!((b["setup"].as_bool(), b["user"].is_null()), (Some(true), true));
    assert_eq!(t.send(Method::GET, "/api/v1/health", Value::Null, &[]).await.status(), StatusCode::OK);
}

#[tokio::test]
async fn setup_rules() {
    let mut t = T::new().await;
    let cred = json!({"user": "ich", "password": "ein langes passwort"});
    t.from = "203.0.113.5:5000";
    assert_eq!(t.send(Method::POST, "/api/v1/setup", cred.clone(), &[]).await.status(), StatusCode::FORBIDDEN);
    // Ein fremder Absender kann sich nicht als privat ausgeben.
    assert_eq!(t.send(Method::POST, "/api/v1/setup", cred.clone(), &[("x-forwarded-for", "10.77.0.2")]).await.status(), StatusCode::FORBIDDEN);
    // Auch im eigenen Netz nicht über einen Proxy, dem niemand vertraut, oder einen, der den Absender verschweigt.
    t.from = "10.77.0.2:5000";
    assert_eq!(t.send(Method::POST, "/api/v1/setup", cred.clone(), &[("x-forwarded-for", "10.77.0.3")]).await.status(), StatusCode::FORBIDDEN);
    t.from = "10.77.0.9:5000";
    for h in [&[][..], &[("x-forwarded-for", "10.77.0.3"), ("x-forwarded-for", "203.0.113.7")], &[("x-forwarded-for", "10.77.0.3, quatsch")], &[("x-forwarded-for", "203.0.113.7:443")]] {
        assert_eq!(t.send(Method::POST, "/api/v1/setup", cred.clone(), h).await.status(), StatusCode::FORBIDDEN, "{h:?}");
    }
    // Eine Webseite, deren Name auf das Heimnetz zeigt.
    t.from = "10.77.0.2:5000";
    for (host, ok) in [("boese.example:8420", false), ("10.77.0.5.boese.example", false), ("", false), ("10.77.0.5:8420", true), ("[fd00::1]:8420", true), ("turm", true), ("turm.local", true)] {
        let mut q = Request::get("/api/v1/boot").header("host", host).body(Body::empty()).unwrap();
        q.extensions_mut().insert(ConnectInfo(t.from.parse::<SocketAddr>().unwrap()));
        let b = body(t.router.clone().oneshot(q).await.unwrap()).await;
        assert_eq!(b["setup_blocked"].is_null(), ok, "{host}");
    }
    let short = t.send(Method::POST, "/api/v1/setup", json!({"user": "ich", "password": "kurz"}), &[]).await;
    assert_eq!(short.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body(short).await["error"]["field"], "password");
    assert_eq!(t.send(Method::POST, "/api/v1/setup", cred.clone(), &[]).await.status(), StatusCode::OK);
    assert_eq!(t.send(Method::POST, "/api/v1/setup", cred, &[]).await.status(), StatusCode::FORBIDDEN);
    assert_eq!(t.send(Method::POST, "/api/v1/setup/restore", json!({}), &[]).await.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn csrf_and_origin() {
    let t = T::signed_in().await;
    let e = || json!({"set": {"name": "a"}});
    for (h, s) in [
        (vec![("x-nodus-token", "falsch")], 403),
        (vec![("x-nodus-token", "")], 403),
        (vec![("origin", "http://boese.example")], 403),
        (vec![("origin", "null")], 403),
        (vec![("sec-fetch-site", "cross-site")], 403),
        (vec![("sec-fetch-site", "same-site")], 403),
        (vec![("origin", "http://nodus:8420"), ("sec-fetch-site", "same-origin")], 201),
    ] {
        assert_eq!(t.send(Method::POST, "/api/v1/entities", e(), &h).await.status().as_u16(), s, "{h:?}");
    }
    // Fremde Seiten können auch keine Anmeldung auslösen.
    assert_eq!(t.send(Method::POST, "/api/v1/login", json!({"user": "ich", "password": "x"}), &[("origin", "http://boese.example")]).await.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn login_limit_and_logout() {
    let mut t = T::signed_in().await;
    assert_eq!(t.send(Method::POST, "/api/v1/logout", json!({}), &[]).await.status(), StatusCode::NO_CONTENT);
    assert_eq!(t.send(Method::GET, "/api/v1/meta", Value::Null, &[]).await.status(), StatusCode::UNAUTHORIZED);
    t.cookie.clear();
    t.token.clear();
    let ok = || json!({"user": "ICH", "password": "ein langes passwort"});
    let r = t.send(Method::POST, "/api/v1/login", ok(), &[]).await;
    assert_eq!(r.status(), StatusCode::OK);
    for _ in 0..6 {
        assert_eq!(t.send(Method::POST, "/api/v1/login", json!({"user": "ich", "password": "falsch"}), &[]).await.status(), StatusCode::UNAUTHORIZED);
    }
    assert_eq!(t.send(Method::POST, "/api/v1/login", ok(), &[]).await.status(), StatusCode::TOO_MANY_REQUESTS);
    // Andere Adresse ist nicht betroffen.
    t.from = "10.77.0.3:5000";
    let r = t.send(Method::POST, "/api/v1/login", ok(), &[]).await;
    assert_eq!(r.status(), StatusCode::OK);
    t.adopt(r).await;
    assert!(t.get("/api/v1/sessions").await.as_array().unwrap().len() >= 2);
    let p = |c: &str| json!({"current": c, "password": "noch ein passwort"});
    assert_eq!(t.send(Method::POST, "/api/v1/password", p("falsch"), &[]).await.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(t.send(Method::POST, "/api/v1/password", p("ein langes passwort"), &[]).await.status(), StatusCode::NO_CONTENT);
    assert_eq!(t.get("/api/v1/sessions").await.as_array().unwrap().len(), 1, "andere Sitzungen enden");
}

#[tokio::test]
async fn proxy_headers() {
    let mut t = T::signed_in().await;
    let ok = json!({"user": "ich", "password": "ein langes passwort"});
    let https = [("x-forwarded-proto", "https"), ("x-forwarded-for", "10.77.5.5"), ("x-forwarded-host", "nodus.example"), ("origin", "https://nodus.example")];
    t.from = "10.77.0.9:1";
    let r = t.send(Method::POST, "/api/v1/login", ok.clone(), &https).await;
    assert!(r.headers()[header::SET_COOKIE].to_str().unwrap().contains("Secure"));
    t.from = "10.77.0.2:1";
    assert_eq!(t.send(Method::POST, "/api/v1/login", ok, &https).await.status(), StatusCode::FORBIDDEN, "ohne eingetragenen Proxy gilt der eigene Host");
}

#[tokio::test]
async fn security_headers() {
    let t = T::new().await;
    for u in ["/", "/api/v1/boot", "/gibt-es-nicht"] {
        let r = t.send(Method::GET, u, Value::Null, &[]).await;
        let csp = r.headers()["content-security-policy"].to_str().unwrap();
        assert!(csp.contains("default-src 'none'") && !csp.contains("unsafe"), "{u}");
        assert_eq!(r.headers()["x-content-type-options"], "nosniff");
    }
}

#[tokio::test]
async fn inventory_flow() {
    let t = T::signed_in().await;
    let n = t.post("/api/v1/networks", json!({"cidr": "10.77.10.0/24", "name": "Server", "vlan": 10, "gateway": "10.77.10.1"})).await["id"].as_i64().unwrap();
    let e = |name: &str, kind: &str, ip: &str| json!({"set": {"name": name, "kind": kind}, "interfaces": [{"medium": "lan", "addresses": [{"ip": ip}]}]});
    let a = t.post("/api/v1/entities", e("atlas", "server", "10.77.10.5")).await["id"].as_i64().unwrap();
    let mut ct = e("app", "container", "10.77.10.20");
    ct["set"]["host"] = json!(a.to_string());
    let c = t.post("/api/v1/entities", ct).await["id"].as_i64().unwrap();
    t.post("/api/v1/entities", e("doppelt", "iot", "10.77.10.20")).await;

    let l = t.get("/api/v1/entities?sort=name").await;
    assert_eq!((l["total"].as_i64(), l["rows"][0]["name"].as_str()), (Some(3), Some("app")));
    assert_eq!(l["rows"][0]["up"], "atlas");
    let l = t.get("/api/v1/entities?sort=ip&desc=true&group=kind").await;
    assert_eq!(l["rows"].as_array().unwrap().iter().map(|r| r["kind"].as_str().unwrap()).collect::<Vec<_>>(), ["container", "iot", "server"]);
    assert_eq!(t.get("/api/v1/entities?q=ist:konflikt").await["total"], 2);
    assert_eq!(t.get("/api/v1/entities?q=host:atlas").await["total"], 1);
    assert_eq!(t.get("/api/v1/entities?q=foo:bar").await["unknown"][0], "foo");
    assert_eq!(t.get("/api/v1/entities?limit=1&offset=1").await["rows"].as_array().unwrap().len(), 1);
    let s = t.get("/api/v1/entities/suggest?key=art").await;
    assert_eq!(s.as_array().unwrap().len(), 3);

    let d = t.get(&format!("/api/v1/entities/{a}")).await;
    assert_eq!((d["children"][0]["id"].as_i64(), d["fields"].as_array().unwrap().len()), (Some(c), 2));
    let nd = t.get(&format!("/api/v1/networks/{n}")).await;
    assert_eq!((nd["cells"][1].as_str(), nd["cells"][5].as_str(), nd["cells"][20].as_str(), nd["cells"].as_array().unwrap().len()), (Some("gateway"), Some("documented"), Some("conflict"), 256));
    assert_eq!(t.get("/api/v1/review").await["conflicts"][0]["claims"].as_array().unwrap().len(), 2);
    let r = t.get("/api/v1/report").await;
    assert_eq!((r["total"].as_i64(), r["networks"][0]["strip"].as_str().unwrap().len()), (Some(3), 64));
    assert_eq!(t.get("/api/v1/tree").await["hosts"][0]["container"], 1);
    assert_eq!(t.get(&format!("/api/v1/tree/network/{n}")).await.as_array().unwrap().len(), 3);
    assert_eq!(t.get("/api/v1/search?q=10.77.10.5").await["entities"][0]["name"], "atlas");

    // Archiviertes verschwindet aus der Liste, bleibt aber auffindbar.
    let op = t.post("/api/v1/entities/bulk", json!({"ids": [c], "archived": true})).await["operation"].as_i64().unwrap();
    assert_eq!(t.get("/api/v1/entities").await["total"], 2);
    assert_eq!(t.get("/api/v1/entities?q=ist:archiviert").await["total"], 1);
    assert_eq!(t.get("/api/v1/review").await["conflicts"].as_array().unwrap().len(), 0);
    t.post(&format!("/api/v1/operations/{op}/undo"), json!({})).await;
    assert_eq!(t.get("/api/v1/entities").await["total"], 3);
}

#[tokio::test]
async fn export_holds_every_value() {
    let t = T::signed_in().await;
    let net = t.post("/api/v1/networks", json!({"name": "Labor", "cidr": "10.77.10.0/24", "vlan": 10, "gateway": "10.77.10.1", "description": "Testaufbau"})).await["id"].as_i64().unwrap();
    t.post(&format!("/api/v1/networks/{net}/ranges"), json!({"type": "dhcp", "from": "10.77.10.100", "to": "10.77.10.199", "label": "Pool"})).await;
    let field = t.post("/api/v1/fields", json!({"name": "Serie", "type": "text", "options": []})).await["id"].as_i64().unwrap();
    let host = t.post("/api/v1/entities", json!({"set": {"name": "Fels", "kind": "server"}})).await["id"].as_i64().unwrap();
    let set = json!({"name": "=1+1", "kind": "disk", "category": "Lager", "hostname": "h77", "host": host.to_string(), "vendor": "Ahorn", "model": "M9", "os": "Linux", "location": "Regal", "url": "http://10.77.10.5", "image": "bild:1", "netmode": "br0", "ports": "80", "description": "Zeile 1\nZeile 2"});
    t.post(
        "/api/v1/entities",
        json!({"set": set, "tags": ["rot", "blau"], "custom": {field.to_string(): "S-77"}, "interfaces": [{"name": "eth7", "mac": "00:00:5e:00:53:77", "medium": "lan", "uplink": host, "uplink_detail": "Port 7", "addresses": [{"ip": "10.77.10.5", "assignment": "static", "scope": "lan"}]}]}),
    )
    .await;
    let raw = async |uri: &str| {
        let r = t.send(Method::GET, uri, Value::Null, &[]).await;
        assert_eq!(r.status(), StatusCode::OK, "{uri}");
        let name = r.headers()["content-disposition"].to_str().unwrap().to_string();
        (name, r.into_body().collect().await.unwrap().to_bytes().to_vec())
    };
    let all = ["=1+1", "Disk", "Lager", "h77", "Fels", "Ahorn", "M9", "Linux", "Regal", "http://10.77.10.5", "bild:1", "br0", "80", "Zeile 1", "Zeile 2", "rot", "blau", "S-77", "eth7", "00:00:5e:00:53:77", "Port 7", "10.77.10.5", "Labor", "10.77.10.0/24", "10.77.10.1", "Testaufbau", "10.77.10.100", "10.77.10.199", "Pool"];
    // XLSX
    let (name, b) = raw("/api/v1/export?format=xlsx&scope=all").await;
    assert!(name.contains("dokumentation") && name.ends_with(".xlsx\""), "{name}");
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(b)).unwrap();
    let mut text = String::new();
    for i in 0..z.len() {
        std::io::Read::read_to_string(&mut z.by_index(i).unwrap(), &mut text).unwrap();
    }
    assert!(!text.contains("<f>"));
    for v in all {
        assert!(text.contains(v), "XLSX ohne {v}");
    }
    // CSV
    let (name, b) = raw("/api/v1/export?format=csv&scope=all").await;
    assert!(name.ends_with(".zip\""));
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(b)).unwrap();
    let mut text = String::new();
    for i in 0..z.len() {
        std::io::Read::read_to_string(&mut z.by_index(i).unwrap(), &mut text).unwrap();
    }
    for v in all {
        assert!(text.contains(v), "CSV ohne {v}");
    }
    assert!(text.contains("'=1+1"));
    // JSON
    let (_, b) = raw("/api/v1/export?format=json&scope=all").await;
    let text = String::from_utf8(b).unwrap();
    for v in all.iter().filter(|v| !matches!(**v, "Disk" | "Zeile 1" | "Zeile 2")) {
        assert!(text.contains(v), "JSON ohne {v}");
    }
    let j: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(j["version"], 1);
    assert!(j["tables"]["user"].is_null() && j["tables"]["session"].is_null());
    assert!(!text.contains("argon2"));
    // Ansicht mit Filter und gewählten Spalten, Verlauf
    let (_, b) = raw("/api/v1/export?format=csv&scope=view&q=art:disk&columns=name,feld-1,location").await;
    assert_eq!(String::from_utf8(b).unwrap(), "\u{feff}\"Name\";\"Serie\";\"Standort\"\r\n\"'=1+1\";\"S-77\";\"Regal\"\r\n");
    let (_, b) = raw("/api/v1/export?format=json&scope=history").await;
    assert!(String::from_utf8(b).unwrap().contains("Labor"));
    for bad in ["format=pdf&scope=all", "format=csv&scope=alles"] {
        assert_eq!(t.send(Method::GET, &format!("/api/v1/export?{bad}"), Value::Null, &[]).await.status(), StatusCode::UNPROCESSABLE_ENTITY);
    }
}

#[tokio::test]
async fn settings_and_modules() {
    let t = T::signed_in().await;
    let put = async |u: &str, v: Value| t.send(Method::PUT, u, v, &[]).await.status().as_u16();
    assert_eq!(put("/api/v1/settings/appearance", json!({"theme": "strang", "scheme": "blaupause", "row": "24", "hints": true})).await, 204);
    assert_eq!(t.get("/api/v1/boot").await["appearance"]["theme"], "strang");
    for (k, v) in [("appearance", json!({"theme": "<b>"})), ("appearance", json!({"x": 1})), ("backup", json!({"keep": 0})), ("geheim", json!({})), ("report", json!([]))] {
        if k == "geheim" {
            continue;
        }
        assert_eq!(put(&format!("/api/v1/settings/{k}"), v.clone()).await, 422, "{k} {v}");
    }
    assert_eq!(put("/api/v1/settings/geheim", json!({"a": 1})).await, 422);
    assert_eq!(put("/api/v1/modules/disks", json!({"enabled": true})).await, 204);
    assert_eq!(put("/api/v1/modules/topology", json!({"enabled": true})).await, 404);
    assert_eq!(put("/api/v1/modules/gibtesnicht", json!({"enabled": true})).await, 404);
}

#[tokio::test]
async fn backups_over_http() {
    let t = T::signed_in().await;
    t.post("/api/v1/entities", json!({"set": {"name": "vorher"}})).await;
    let name = t.post("/api/v1/backups", json!({})).await["name"].as_str().unwrap().to_string();
    let r = t.send(Method::GET, &format!("/api/v1/backups/{name}"), Value::Null, &[]).await;
    assert!(r.headers()[header::CONTENT_DISPOSITION].to_str().unwrap().contains("attachment"));
    let file = r.into_body().collect().await.unwrap().to_bytes();
    assert!(file.starts_with(b"SQLite format 3"));
    assert_eq!(t.send(Method::GET, "/api/v1/backups/..%2Fnodus.db", Value::Null, &[]).await.status(), StatusCode::NOT_FOUND);
    assert_eq!(t.send(Method::POST, "/api/v1/backups/upload", json!("quatsch"), &[]).await.status(), StatusCode::UNPROCESSABLE_ENTITY);

    // Auf einem leeren System über die Einrichtung wiederherstellen und anmelden.
    let f = T::new().await;
    let mut q = Request::post("/api/v1/setup/restore").header("host", "nodus").body(Body::from(file)).unwrap();
    q.extensions_mut().insert(ConnectInfo("10.77.0.2:1".parse::<SocketAddr>().unwrap()));
    assert_eq!(f.router.clone().oneshot(q).await.unwrap().status(), StatusCode::NO_CONTENT);
    let r = f.send(Method::POST, "/api/v1/login", json!({"user": "ich", "password": "ein langes passwort"}), &[]).await;
    assert_eq!(r.status(), StatusCode::OK);
    assert_eq!(f.app.store.inventory().await.unwrap().entities[0].name, "vorher");
}

/// Wer die Übertragung vor der Einrichtung beginnt und danach beendet, ersetzt nichts.
#[tokio::test]
async fn held_open_restore_is_refused() {
    let t = T::signed_in().await;
    let name = t.post("/api/v1/backups", json!({})).await["name"].as_str().unwrap().to_string();
    let file = t.send(Method::GET, &format!("/api/v1/backups/{name}"), Value::Null, &[]).await.into_body().collect().await.unwrap().to_bytes();
    let f = T::new().await;
    let (tx, rx) = tokio::sync::mpsc::channel::<Result<Vec<u8>, std::io::Error>>(1);
    let stream = futures_util::stream::unfold(rx, |mut rx| async move { rx.recv().await.map(|x| (x, rx)) });
    let mut q = Request::post("/api/v1/setup/restore").header("host", "nodus").body(Body::from_stream(stream)).unwrap();
    q.extensions_mut().insert(ConnectInfo("10.77.0.66:1".parse::<SocketAddr>().unwrap()));
    let held = tokio::spawn(f.router.clone().oneshot(q));
    tx.send(Ok(file[..1000].to_vec())).await.unwrap();
    tx.send(Ok(file[1000..2000].to_vec())).await.unwrap();
    let mut q = Request::post("/api/v1/setup/restore").header("host", "nodus").body(Body::empty()).unwrap();
    q.extensions_mut().insert(ConnectInfo("10.77.0.67:1".parse::<SocketAddr>().unwrap()));
    assert_eq!(f.router.clone().oneshot(q).await.unwrap().status(), StatusCode::CONFLICT, "nur eine Übertragung vor der Anmeldung");
    assert_eq!(f.send(Method::POST, "/api/v1/setup", json!({"user": "besitz", "password": "ein anderes passwort"}), &[]).await.status(), StatusCode::OK);
    tx.send(Ok(file[2000..].to_vec())).await.unwrap();
    drop(tx);
    assert_eq!(held.await.unwrap().unwrap().status(), StatusCode::CONFLICT);
    assert_eq!(f.send(Method::POST, "/api/v1/login", json!({"user": "besitz", "password": "ein anderes passwort"}), &[]).await.status(), StatusCode::OK);
    assert!(std::fs::read_dir(f._dir.path()).unwrap().flatten().all(|e| !e.file_name().to_string_lossy().starts_with("restore.")));
}

/// Gleichzeitige Versuche umgehen die Wartezeit nicht.
#[tokio::test]
async fn parallel_logins_are_counted() {
    let mut t = T::signed_in().await;
    (t.cookie, t.token) = (String::new(), String::new());
    t.from = "10.77.0.80:1";
    let all = futures_util::future::join_all((0..12).map(|_| t.send(Method::POST, "/api/v1/login", json!({"user": "ich", "password": "falsch falsch falsch"}), &[]))).await;
    assert!(all.iter().filter(|r| r.status() == StatusCode::UNAUTHORIZED).count() <= 6);
    assert_eq!((t.app.limiter.count("ip 10.77.0.80"), t.app.limiter.count("konto ich")), (6, 6));
    // Überlange Namen werden nie zum Schlüssel.
    t.from = "10.77.0.81:1";
    assert_eq!(t.send(Method::POST, "/api/v1/login", json!({"user": "x".repeat(400_000), "password": "y"}), &[]).await.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(t.app.limiter.count("konto "), 1);
    // Viele fremde Versuche sperren die Person an ihrem gewohnten Gerät nicht aus.
    t.app.limiter.hold("konto ich");
    t.from = "10.77.1.99:1";
    assert_eq!(t.send(Method::POST, "/api/v1/login", json!({"user": "ich", "password": "ein langes passwort"}), &[]).await.status(), StatusCode::TOO_MANY_REQUESTS);
    t.from = "10.77.0.2:5000";
    assert_eq!(t.send(Method::POST, "/api/v1/login", json!({"user": "ich", "password": "ein langes passwort"}), &[]).await.status(), StatusCode::OK);
}

#[tokio::test]
async fn daily_job() {
    let t = T::signed_in().await;
    crate::jobs::daily(&t.app).await.unwrap();
    crate::jobs::daily(&t.app).await.unwrap();
    assert_eq!(t.app.store.backups().await.unwrap().iter().filter(|b| b.kind == "daily").count(), 1);
}

#[tokio::test]
async fn bodies_are_limited() {
    let t = T::signed_in().await;
    let big = json!({"set": {"name": "x".repeat(600 * 1024)}});
    assert_eq!(t.send(Method::POST, "/api/v1/entities", big, &[]).await.status(), StatusCode::PAYLOAD_TOO_LARGE);
    let deep = t.send(Method::POST, "/api/v1/entities", json!({"unbekannt": 1}), &[]).await;
    assert_eq!(deep.status(), StatusCode::UNPROCESSABLE_ENTITY);
}

/// Erfundenes Unraid, das jede Abfrage beantwortet und die Anfragen mitschreibt.
async fn fake(seen: std::sync::Arc<std::sync::Mutex<Vec<String>>>) -> String {
    use axum::{extract::State, routing::any, Json};
    type Seen = std::sync::Arc<std::sync::Mutex<Vec<String>>>;
    async fn answer(State(seen): State<Seen>, r: Request<Body>) -> (StatusCode, Json<Value>) {
        let (p, b) = r.into_parts();
        let b = b.collect().await.unwrap().to_bytes();
        let q = String::from_utf8_lossy(&b).into_owned();
        seen.lock().unwrap().push(format!("{} {} {q}", p.method, p.uri.path()));
        if p.headers.get("x-api-key").map(|v| v.as_bytes()) != Some(b"schluessel-4711") {
            return (StatusCode::UNAUTHORIZED, Json(json!({})));
        }
        let d = if q.contains("versions") {
            json!({"info": {"os": {"hostname": "fels"}, "versions": {"core": {"unraid": "7.2.0", "api": "4.32.1"}}, "baseboard": {}, "system": {}}})
        } else if q.contains("networkInterfaces") {
            json!({"info": {"networkInterfaces": [{"name": "eth0", "macAddress": "00:00:5e:00:53:10", "internal": false, "ipv4Addresses": [{"address": "10.77.20.10"}], "ipv6Addresses": []}]}})
        } else if q.contains("containers") {
            json!({"docker": {"containers": [{"id": "s:c1", "names": ["/medien"], "image": "bild:1", "state": "RUNNING", "labels": {}, "ports": [], "hostConfig": {"networkMode": "host"}, "networkSettings": {"Networks": {}}}]}})
        } else if q.contains("ipam") {
            json!({"docker": {"networks": []}})
        } else if q.contains("domains") {
            json!({"vms": {"domains": []}})
        } else {
            json!({"server": {"name": "Fels", "lanip": "10.77.20.10"}})
        };
        (StatusCode::OK, Json(json!({"data": d})))
    }
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(l, Router::new().fallback(any(answer)).with_state(seen)).await });
    url
}

#[tokio::test]
async fn integration_from_form_to_inventory() {
    let t = T::signed_in().await;
    let seen = std::sync::Arc::new(std::sync::Mutex::new(vec![]));
    let url = fake(seen.clone()).await;
    let form = |secret: &str| json!({"kind": "unraid", "name": "Fels", "base_url": url, "secret": secret, "options": {"archive": true}});
    for (bad, field) in [(json!({"kind": "x", "name": "a", "base_url": "https://10.77.0.1", "secret": "a"}), "kind"), (json!({"kind": "unraid", "name": "a", "base_url": "ftp://a", "secret": "a"}), "base_url"), (json!({"kind": "unraid", "name": "a", "base_url": "https://10.77.0.1"}), "secret"), (json!({"kind": "unraid", "name": "a", "base_url": "https://10.77.0.1", "secret": "a", "options": {"x": 1}}), "options")] {
        let r = t.send(Method::POST, "/api/v1/integrations", bad, &[]).await;
        assert_eq!(r.status(), StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(body(r).await["error"]["field"], field);
    }
    let id = t.post("/api/v1/integrations", form("falsch-0815")).await["id"].as_i64().unwrap();
    let u = format!("/api/v1/integrations/{id}");
    // Ohne bestandene Prüfung kein Abgleich.
    assert_eq!(t.send(Method::POST, &format!("{u}/sync"), json!({}), &[]).await.status(), StatusCode::CONFLICT);
    assert!(seen.lock().unwrap().is_empty());
    let r = t.post(&format!("{u}/check"), json!({})).await;
    assert_eq!((r["ok"].as_bool(), r["diagnosis"].as_str()), (Some(false), Some("unauthorized")));
    assert_eq!(t.send(Method::POST, &format!("{u}/sync"), json!({}), &[]).await.status(), StatusCode::CONFLICT);
    assert_eq!(t.send(Method::PUT, &u, form("schluessel-4711"), &[]).await.status(), StatusCode::NO_CONTENT);
    let r = t.post(&format!("{u}/check"), json!({})).await;
    assert_eq!(r["ok"], true, "{r}");
    // Der Bericht nennt weder Namen noch Adressen.
    let s = r.to_string();
    assert!(!s.contains("10.77") && !s.contains("fels") && !s.contains("medien") && !s.contains("00:00:5e"), "{s}");
    assert_eq!(t.get("/api/v1/entities").await["total"], 0, "die Prüfung legt nichts an");
    let run = t.post(&format!("{u}/sync"), json!({})).await;
    assert_eq!((run["result"].as_str(), run["counts"]["created"].as_i64()), (Some("ok"), Some(2)), "{run}");
    let l = t.get("/api/v1/entities").await;
    assert_eq!(l["total"], 2);
    let m = l["rows"].as_array().unwrap().iter().find(|r| r["name"] == "medien").unwrap();
    assert_eq!((m["status"].as_str(), m["host_name"].as_str(), m["sources"][0].as_str()), (Some("online"), Some("Fels"), Some("unraid")));
    // Nur die eine erlaubte Anfrage, nie eine Änderung.
    assert!(seen.lock().unwrap().iter().all(|s| s.starts_with("POST /graphql ") && !s.contains("mutation")));
    // Der Zugang taucht nirgends auf.
    let e = m["id"].as_i64().unwrap();
    for p in ["integrations".to_string(), format!("integrations/{id}/runs"), format!("entities/{e}"), "changes".into(), "meta".into(), "report".into(), "review".into(), "export?format=json&scope=all".into()] {
        let x = t.get(&format!("/api/v1/{p}")).await.to_string();
        assert!(!x.contains("4711") && !x.contains("0815"), "{p}");
    }
    // Auch nicht in der Datenbank.
    for f in ["nodus.db", "nodus.db-wal"] {
        let b = std::fs::read(t._dir.path().join(f)).unwrap_or_default();
        assert!(!b.windows(9).any(|w| w == b"luessel-4"), "{f}");
    }
    // Adresse geändert, Zugang fehlt: abgelehnt.
    let mut other = form("");
    other["base_url"] = json!("http://10.77.0.5");
    assert_eq!(t.send(Method::PUT, &u, other, &[]).await.status(), StatusCode::UNPROCESSABLE_ENTITY);
    // Fällt das System aus, bleiben die Daten.
    let mut gone = form("schluessel-4711");
    gone["base_url"] = json!("http://127.0.0.1:9");
    assert!(t.send(Method::PUT, &u, gone, &[]).await.status().is_success());
    t.app.store.exec("UPDATE integration SET passed = 1").await.unwrap();
    let run = t.post(&format!("{u}/sync"), json!({})).await;
    assert_eq!((run["result"].as_str(), run["diagnosis"].as_str()), (Some("error"), Some("unreachable")));
    assert_eq!(t.get("/api/v1/entities").await["total"], 2);
    let x = t.get("/api/v1/review").await;
    assert_eq!(x["broken"][0]["name"], "Fels", "{x} {}", t.get("/api/v1/integrations").await);
    let r = t.send(Method::DELETE, &format!("{u}?discard=true"), Value::Null, &[]).await;
    assert_eq!(r.status(), StatusCode::NO_CONTENT);
    assert_eq!(t.get("/api/v1/entities").await["total"], 0);
}

#[tokio::test]
async fn sealed_backup_over_http() {
    let t = T::signed_in().await;
    t.post("/api/v1/integrations", json!({"kind": "unraid", "name": "Fels", "base_url": "https://10.77.0.1", "secret": "schluessel-4711"})).await;
    let n = t.post("/api/v1/backups", json!({"password": "ein gutes Passwort ä%"})).await["name"].as_str().unwrap().to_string();
    let u = format!("/api/v1/backups/{n}/restore");
    assert_eq!(t.send(Method::POST, &u, json!({}), &[("x-nodus-unlock", "falsch")]).await.status(), StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(t.send(Method::POST, &u, json!({}), &[("x-nodus-unlock", "ein%20gutes%20Passwort%20%C3%A4%25")]).await.status(), StatusCode::NO_CONTENT);
    assert_eq!(t.app.store.with_secret(&t.app.vault, 1).await.unwrap().1.unwrap().as_str(), "schluessel-4711");
}
