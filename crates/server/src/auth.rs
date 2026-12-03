use crate::{
    error::{ApiError, ApiResult},
    Shared,
};
use argon2::{password_hash::SaltString, Argon2, PasswordHash, PasswordHasher, PasswordVerifier};
use axum::{
    extract::{ConnectInfo, Request, State},
    http::{header, HeaderMap, HeaderValue, Method, StatusCode},
    middleware::Next,
    response::{IntoResponse, Response},
};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    net::{IpAddr, SocketAddr},
    sync::{LazyLock, Mutex},
    time::{Duration, Instant},
};
use subtle::ConstantTimeEq;

pub const COOKIE: &str = "nodus_session";
pub const MIN_PASSWORD: usize = 12;
const SETUP_WINDOW: Duration = Duration::from_secs(3600);

/// Angemeldete Person, von der Zugangsprüfung an die Anfrage gehängt.
#[derive(Clone)]
pub struct Me {
    pub id: i64,
    pub name: String,
    pub csrf: String,
    pub token: Vec<u8>,
}

/// Gegenstelle nach Auswertung vertrauenswürdiger Proxys.
#[derive(Clone, Copy)]
pub struct Peer {
    pub ip: IpAddr,
    pub https: bool,
    /// Die Adresse ist belegt: direkt verbunden oder von einem eingetragenen Proxy genannt.
    pub known: bool,
}

pub fn random<const N: usize>() -> ApiResult<[u8; N]> {
    let mut b = [0; N];
    getrandom::fill(&mut b).map_err(|_| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "internal", "Kein Zufall verfügbar."))?;
    Ok(b)
}

pub fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

pub fn token_hash(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

pub async fn hash_password(app: &Shared, password: String) -> ApiResult<String> {
    let n = password.chars().count();
    if n < MIN_PASSWORD {
        return Err(ApiError::invalid("password", format!("Mindestens {MIN_PASSWORD} Zeichen.")));
    }
    if n > 200 {
        return Err(ApiError::invalid("password", "Höchstens 200 Zeichen."));
    }
    let salt = random::<16>()?;
    let _q = queue(app)?;
    let _p = app.hashing.acquire().await;
    let oops = |_| ApiError::new(StatusCode::INTERNAL_SERVER_ERROR, "internal", "Das Passwort ließ sich nicht verarbeiten.");
    tokio::task::spawn_blocking(move || {
        let salt = SaltString::encode_b64(&salt).map_err(|_| ())?;
        Argon2::default().hash_password(password.as_bytes(), &salt).map(|h| h.to_string()).map_err(|_| ())
    })
    .await
    .map_err(|_| ())
    .and_then(|r| r)
    .map_err(oops)
}

/// Begrenzt, wie viele Passwörter zugleich auf ihre Berechnung warten.
fn queue(app: &Shared) -> ApiResult<tokio::sync::SemaphorePermit<'_>> {
    app.hash_queue.try_acquire().map_err(|_| ApiError::new(StatusCode::TOO_MANY_REQUESTS, "wait", "Gerade laufen zu viele Anmeldungen. Bitte gleich noch einmal versuchen."))
}

/// Prüft auch ohne passendes Konto gegen einen Vergleichswert, damit die Antwortzeit nichts verrät.
pub async fn verify(app: &Shared, stored: Option<String>, password: String) -> ApiResult<bool> {
    if password.len() > 1000 {
        return Ok(false);
    }
    static DUMMY: LazyLock<String> = LazyLock::new(|| {
        let salt = SaltString::encode_b64(b"nodus-nx-dummy-s").expect("fester Wert");
        Argon2::default().hash_password(b"kein konto", &salt).expect("fester Wert").to_string()
    });
    let _q = queue(app)?;
    let _p = app.hashing.acquire().await;
    let ok = tokio::task::spawn_blocking(move || {
        let known = stored.is_some();
        let s = stored.unwrap_or_else(|| DUMMY.clone());
        let ok = PasswordHash::new(&s).is_ok_and(|h| Argon2::default().verify_password(password.as_bytes(), &h).is_ok());
        ok && known
    })
    .await
    .unwrap_or(false);
    Ok(ok)
}

/// Wachsende Wartezeit je Adresse und, großzügiger, je Konto.
#[derive(Default)]
pub struct Limiter(Mutex<HashMap<String, (u32, Instant)>>);

impl Limiter {
    /// Prüft die Wartezeit und zählt den Versuch sofort, damit gleichzeitige Versuche sie nicht umgehen. Nach Erfolg folgt `clear`.
    pub fn take(&self, keys: &[(String, u32)]) -> ApiResult<()> {
        let mut m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let wait = keys.iter().filter_map(|(k, _)| m.get(k)).map(|x| x.1.saturating_duration_since(Instant::now())).max().unwrap_or_default();
        if !wait.is_zero() {
            let s = wait.as_secs() + 1;
            return Err(ApiError::new(StatusCode::TOO_MANY_REQUESTS, "wait", format!("Zu viele Versuche. Bitte {s} Sekunden warten.")));
        }
        if m.len() > 10_000 {
            let now = Instant::now();
            m.retain(|_, v| v.1 > now);
        }
        for (k, free) in keys {
            let e = m.entry(k.clone()).or_insert((0, Instant::now()));
            e.0 += 1;
            if e.0 > *free {
                e.1 = Instant::now() + Duration::from_secs(1 << (e.0 - free).min(8)).min(Duration::from_secs(300));
            }
        }
        Ok(())
    }
    pub fn clear(&self, keys: &[(String, u32)]) {
        let mut m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        keys.iter().for_each(|(k, _)| {
            m.remove(k);
        });
    }
    /// Sperrt für eine Minute, damit Tests nicht von der Geschwindigkeit des Rechners abhängen.
    #[cfg(test)]
    pub fn hold(&self, key: &str) {
        let mut m = self.0.lock().unwrap_or_else(|e| e.into_inner());
        m.insert(key.into(), (40, Instant::now() + Duration::from_secs(60)));
    }
    #[cfg(test)]
    pub fn count(&self, key: &str) -> u32 {
        self.0.lock().unwrap_or_else(|e| e.into_inner()).get(key).map_or(0, |x| x.0)
    }
}

/// `familiar`: von dieser Adresse gibt es schon eine Sitzung. Dann zählt nur sie, damit Fremde das Konto nicht aussperren können.
pub fn limit_keys(peer: &Peer, user: &str, familiar: bool) -> Vec<(String, u32)> {
    // Ein Gerät wechselt seine IPv6-Adresse beliebig innerhalb von /64.
    let place = match peer.ip {
        IpAddr::V4(a) => a.to_string(),
        IpAddr::V6(a) => a.segments()[..4].iter().map(|s| format!("{s:x}:")).collect(),
    };
    let mut keys = vec![(format!("ip {place}"), 5)];
    if !familiar {
        keys.push((format!("konto {}", user.to_lowercase()), 30));
    }
    keys
}

/// Namen, die im Internet niemand anmelden kann. Schützt die Einrichtung vor Webseiten, die ihren Namen auf eine Adresse im Heimnetz umbiegen.
fn local_name(host: &str) -> bool {
    let name = match host.strip_prefix('[') {
        Some(v6) => return v6.split_once(']').is_some_and(|x| x.0.parse::<std::net::Ipv6Addr>().is_ok()),
        None => host.rsplit_once(':').map_or(host, |x| x.0).trim_end_matches('.').to_ascii_lowercase(),
    };
    name.parse::<std::net::Ipv4Addr>().is_ok()
        || (!name.is_empty() && !name.contains('.'))
        || [".local", ".lan", ".home", ".internal", ".localdomain", ".home.arpa", ".localhost"].iter().any(|e| name.ends_with(e))
}

fn is_private(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(a) => a.is_private() || a.is_loopback() || a.is_link_local(),
        IpAddr::V6(a) => a.is_loopback() || a.is_unique_local() || a.is_unicast_link_local(),
    }
}

/// Ersteinrichtung nur ohne Konto, aus privaten Adressen und in der ersten Stunde.
pub async fn setup_allowed(app: &Shared, peer: &Peer, h: &HeaderMap) -> ApiResult<()> {
    let no = |m: &str| Err(ApiError::new(StatusCode::FORBIDDEN, "setup_closed", m));
    if app.store.has_user().await? {
        return no("Nodus.nx ist bereits eingerichtet.");
    }
    if !peer.known {
        return no("Die Anfrage kommt über einen Proxy, der nicht in NODUS_TRUSTED_PROXIES steht oder den Absender nicht nennt. Bitte für die Einrichtung die IP-Adresse des Servers mit dem Port öffnen.");
    }
    if !h.get(header::HOST).and_then(|v| v.to_str().ok()).is_some_and(local_name) {
        return no("Für die Einrichtung bitte die IP-Adresse oder den Namen des Servers im Heimnetz öffnen.");
    }
    if !is_private(peer.ip) {
        return no("Die Einrichtung ist nur aus dem eigenen Netz möglich.");
    }
    if app.started.elapsed() > SETUP_WINDOW {
        return no("Die Einrichtung ist nur in der ersten Stunde nach dem Start möglich. Bitte den Container neu starten.");
    }
    Ok(())
}

pub fn cookie(token: &str, peer: &Peer) -> HeaderValue {
    let age = if token.is_empty() { 0 } else { 30 * 86_400 };
    let secure = if peer.https { "; Secure" } else { "" };
    HeaderValue::from_str(&format!("{COOKIE}={token}; Path=/; HttpOnly; SameSite=Strict; Max-Age={age}{secure}")).unwrap_or_else(|_| HeaderValue::from_static(""))
}

fn cookie_token(h: &HeaderMap) -> Option<String> {
    h.get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|p| p.trim().strip_prefix(COOKIE)?.strip_prefix('='))
        .map(Into::into)
        .next()
}

pub fn peer_of(app: &Shared, addr: Option<SocketAddr>, h: &HeaderMap) -> Peer {
    let direct = addr.map_or(IpAddr::from([127, 0, 0, 1]), |a| a.ip().to_canonical());
    if !app.config.trusts(direct) {
        return Peer { ip: direct, https: false, known: !h.contains_key("x-forwarded-for") && !h.contains_key("forwarded") };
    }
    let get = |n: &str| h.get(n).and_then(|v| v.to_str().ok());
    // Von rechts: der erste Eintrag, der selbst kein eingetragener Proxy ist.
    // Ein unlesbarer Eintrag beendet die Suche, was links davon steht, kann frei erfunden sein.
    let list: Option<Vec<&str>> = h.get_all("x-forwarded-for").iter().map(|v| v.to_str().ok()).collect();
    let parse = |s: &str| s.parse::<IpAddr>().ok().or_else(|| s.parse::<SocketAddr>().ok().map(|a| a.ip())).map(|i| i.to_canonical());
    let found = list.unwrap_or_default().iter().rev().flat_map(|v| v.rsplit(',')).map(|s| parse(s.trim())).find(|i| !i.is_some_and(|i| app.config.trusts(i))).flatten();
    Peer { ip: found.unwrap_or(direct), https: get("x-forwarded-proto") == Some("https"), known: found.is_some() }
}

/// Herkunft der Anfrage bei Änderungen: gleiche Seite, sonst Ablehnung.
fn same_origin(app: &Shared, direct: IpAddr, h: &HeaderMap) -> bool {
    let get = |n: &str| h.get(n).and_then(|v| v.to_str().ok());
    if get("sec-fetch-site").is_some_and(|s| s != "same-origin" && s != "none") {
        return false;
    }
    match get("origin") {
        None => true,
        Some(o) => {
            let host = if app.config.trusts(direct) { get("x-forwarded-host").or(get("host")) } else { get("host") };
            o.split_once("://").map(|x| x.1) == host && host.is_some()
        }
    }
}

/// Läuft vor jeder API-Anfrage: Gegenstelle, Herkunft, Sitzung, Token.
pub async fn guard(State(app): State<Shared>, mut req: Request, next: Next) -> Response {
    let addr = req.extensions().get::<ConnectInfo<SocketAddr>>().map(|c| c.0);
    let peer = peer_of(&app, addr, req.headers());
    req.extensions_mut().insert(peer);
    let direct = addr.map_or(peer.ip, |a| a.ip().to_canonical());
    let path = req.uri().path().to_string();
    let changes = !matches!(*req.method(), Method::GET | Method::HEAD);
    if changes && !same_origin(&app, direct, req.headers()) {
        return ApiError::new(StatusCode::FORBIDDEN, "origin", "Die Anfrage kommt von einer anderen Seite.").into_response();
    }
    let me = match cookie_token(req.headers()) {
        Some(t) => {
            let h = token_hash(&t);
            match app.store.session(&h).await {
                Ok(s) => s.map(|s| Me { id: s.user_id, name: s.user, csrf: s.csrf, token: h }),
                Err(e) => return ApiError::from(e).into_response(),
            }
        }
        None => None,
    };
    let open = matches!(path.trim_start_matches("/api/v1"), "/boot" | "/health" | "/login" | "/setup" | "/setup/restore");
    match me {
        Some(me) => {
            let sent = req.headers().get("x-nodus-token").map(|v| v.as_bytes()).unwrap_or_default();
            if changes && !open && !bool::from(sent.ct_eq(me.csrf.as_bytes())) {
                return ApiError::new(StatusCode::FORBIDDEN, "token", "Die Seite ist veraltet. Bitte neu laden.").into_response();
            }
            req.extensions_mut().insert(me);
        }
        None if open => {}
        None => return ApiError::new(StatusCode::UNAUTHORIZED, "login", "Bitte anmelden.").into_response(),
    }
    let mut res = next.run(req).await;
    res.headers_mut().entry(header::CACHE_CONTROL).or_insert(HeaderValue::from_static("no-store"));
    res
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limiter_grows() {
        let l = Limiter::default();
        let k = vec![("a".to_string(), 2)];
        for _ in 0..3 {
            assert!(l.take(&k).is_ok());
        }
        assert_eq!(l.take(&k).unwrap_err().status, StatusCode::TOO_MANY_REQUESTS);
        l.clear(&k);
        assert!(l.take(&k).is_ok());
    }

    #[test]
    fn private_ranges() {
        for s in ["10.77.0.2", "172.17.0.1", "192.168.7.7", "127.0.0.1", "fd00::1", "::ffff:10.77.0.2"] {
            assert!(is_private(s.parse().unwrap()), "{s}");
        }
        for s in ["203.0.113.5", "2001:db8::1"] {
            assert!(!is_private(s.parse().unwrap()), "{s}");
        }
    }
}
