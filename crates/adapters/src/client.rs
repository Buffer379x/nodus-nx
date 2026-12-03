use crate::{guard::Policy, tls, Diagnosis, Secret};
use bytes::Bytes;
use http_body_util::{BodyExt, Full, LengthLimitError, Limited};
use hyper::{
    client::conn::http1::{handshake, SendRequest},
    header, Method, Request, StatusCode,
};
use hyper_util::rt::TokioIo;
use serde_json::Value;
use std::{fmt, sync::Arc, time::Duration};
use tokio::{net::TcpStream, sync::Mutex, time::timeout};
use tokio_rustls::{rustls::pki_types::ServerName, TlsConnector};

const MAX_BODY: usize = 20 * 1024 * 1024;

/// Erlaubte Anfrage: Methode und Pfad, `{}` steht für genau einen Abschnitt.
pub type Rule = (&'static str, &'static str);

#[derive(Clone, Debug, PartialEq)]
pub struct BaseUrl {
    pub https: bool,
    pub host: String,
    pub port: u16,
    pub path: String,
}

impl BaseUrl {
    pub fn parse(s: &str) -> Result<Self, Diagnosis> {
        let bad = |t: &str| Diagnosis::Url(t.into());
        let s = s.trim().trim_end_matches('/');
        let (https, rest) = match s.split_once("://") {
            Some((p, r)) if p.eq_ignore_ascii_case("https") => (true, r),
            Some((p, r)) if p.eq_ignore_ascii_case("http") => (false, r),
            _ => return Err(bad("Die Adresse muss mit http:// oder https:// beginnen.")),
        };
        if rest.contains(['?', '#', '@', ' ', '\\', '%']) || rest.chars().any(char::is_control) {
            return Err(bad("Die Adresse darf weder Zugangsdaten noch Parameter enthalten."));
        }
        let (auth, path) = rest.split_once('/').map_or((rest, String::new()), |(a, p)| (a, format!("/{p}")));
        let (host, port) = match auth.strip_prefix('[') {
            Some(v6) => {
                let (h, p) = v6.split_once(']').ok_or_else(|| bad("Die Klammer der IPv6-Adresse fehlt."))?;
                (h, p.strip_prefix(':'))
            }
            None => auth.split_once(':').map_or((auth, None), |(h, p)| (h, Some(p))),
        };
        let port = match port {
            Some(p) => p.parse().ok().filter(|p| *p > 0).ok_or_else(|| bad("Der Port ist ungültig."))?,
            None => if https { 443 } else { 80 },
        };
        if host.is_empty() || !host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ':')) {
            return Err(bad("Der Name des Systems ist ungültig."));
        }
        Ok(Self { https, host: host.to_ascii_lowercase(), port, path })
    }
    fn authority(&self) -> String {
        let h = if self.host.contains(':') { format!("[{}]", self.host) } else { self.host.clone() };
        if self.port == if self.https { 443 } else { 80 } { h } else { format!("{h}:{}", self.port) }
    }
}

impl fmt::Display for BaseUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}://{}{}", if self.https { "https" } else { "http" }, self.authority(), self.path)
    }
}

/// Ziel einer Integration.
#[derive(Clone, Debug)]
pub struct Target {
    pub base: BaseUrl,
    pub pin: Option<String>,
    pub policy: Policy,
    pub timeout: Duration,
}

/// Verbindung zu genau einem System mit fester Liste erlaubter Anfragen.
pub struct Client {
    target: Target,
    rules: &'static [Rule],
    headers: Vec<(&'static str, Secret)>,
    conn: Mutex<Option<SendRequest<Full<Bytes>>>>,
}

impl Client {
    pub fn new(target: Target, rules: &'static [Rule], headers: Vec<(&'static str, Secret)>) -> Self {
        Self { target, rules, headers, conn: Mutex::new(None) }
    }
    pub fn set_header(&mut self, name: &'static str, value: Secret) {
        self.headers.retain(|h| h.0 != name);
        self.headers.push((name, value));
    }
    pub fn target(&self) -> &Target {
        &self.target
    }

    fn permitted(&self, method: &str, path: &str) -> bool {
        let seg = |s: &str| !s.is_empty() && s != "." && s != ".." && s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':'));
        self.rules.iter().any(|(m, p)| {
            let (a, b): (Vec<&str>, Vec<&str>) = (p.split('/').collect(), path.split('/').collect());
            *m == method && a.len() == b.len() && a.iter().zip(&b).all(|(x, y)| if *x == "{}" { seg(y) } else { x == y })
        })
    }

    async fn connect(&self) -> Result<SendRequest<Full<Bytes>>, Diagnosis> {
        let t = &self.target;
        let addr = t.policy.resolve(&t.base.host, t.base.port).await?;
        let tcp = timeout(Duration::from_secs(5), TcpStream::connect(addr)).await.map_err(|_| Diagnosis::Unreachable)?.map_err(|_| Diagnosis::Unreachable)?;
        let _ = tcp.set_nodelay(true);
        if !t.base.https {
            return open(TokioIo::new(tcp)).await;
        }
        let (cfg, seen) = tls::config(t.pin.as_deref()).map_err(|e| Diagnosis::Tls(e.to_string()))?;
        let name = ServerName::try_from(t.base.host.clone()).map_err(|_| Diagnosis::Url("Der Name des Systems ist ungültig.".into()))?;
        match timeout(Duration::from_secs(10), TlsConnector::from(cfg).connect(name, tcp)).await {
            Ok(Ok(s)) => open(TokioIo::new(s)).await,
            Ok(Err(e)) => Err(match seen.lock().ok().and_then(|mut s| s.take()) {
                Some(fingerprint) if t.pin.is_some() => Diagnosis::PinChanged { fingerprint },
                Some(fingerprint) => Diagnosis::Untrusted { fingerprint },
                None => Diagnosis::Tls(short(&e.to_string())),
            }),
            Err(_) => Err(Diagnosis::Timeout),
        }
    }

    /// Sendet eine erlaubte Anfrage und liest JSON.
    pub async fn json(&self, method: &str, path: &str, query: &[(&str, &str)], body: Option<&Value>) -> Result<Value, Diagnosis> {
        let (status, bytes) = timeout(self.target.timeout, self.send(method, path, query, body)).await.map_err(|_| Diagnosis::Timeout)??;
        let v = serde_json::from_slice::<Value>(&bytes);
        match status.as_u16() {
            200..=299 => v.map_err(|_| Diagnosis::NotJson),
            // GraphQL meldet Fehler in der Abfrage mit 400 und JSON.
            400 if v.as_ref().is_ok_and(|v| v.get("errors").is_some()) => v.map_err(|_| Diagnosis::NotJson),
            401 => Err(Diagnosis::Unauthorized),
            403 => Err(Diagnosis::Forbidden),
            404 => Err(Diagnosis::NotFound),
            429 => Err(Diagnosis::RateLimited),
            s @ 500..=599 => Err(Diagnosis::Server(s)),
            s => Err(Diagnosis::Status(s)),
        }
    }

    async fn send(&self, method: &str, path: &str, query: &[(&str, &str)], body: Option<&Value>) -> Result<(StatusCode, Bytes), Diagnosis> {
        if !self.permitted(method, path) {
            tracing::error!(method, "Nicht erlaubte Anfrage verhindert");
            return Err(Diagnosis::NotAllowed);
        }
        let mut uri = format!("{}{path}", self.target.base.path);
        for (i, (k, v)) in query.iter().enumerate() {
            let ok = |s: &str| s.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
            if !ok(k) || !ok(v) {
                return Err(Diagnosis::NotAllowed);
            }
            uri.push_str(&format!("{}{k}={v}", if i == 0 { '?' } else { '&' }));
        }
        let m = Method::from_bytes(method.as_bytes()).map_err(|_| Diagnosis::NotAllowed)?;
        let mut conn = self.conn.lock().await;
        let mut fresh = false;
        let mut kept = conn.take();
        if let Some(c) = &mut kept
            && c.ready().await.is_err()
        {
            kept = None;
        }
        let mut sender = match kept {
            Some(c) => c,
            None => {
                fresh = true;
                self.connect().await?
            }
        };
        loop {
            let mut r = Request::builder()
                .method(m.clone())
                .uri(&uri)
                .header(header::HOST, self.target.base.authority())
                .header(header::ACCEPT, "application/json")
                .header(header::USER_AGENT, "nodus-nx");
            for (k, v) in &self.headers {
                let mut value = header::HeaderValue::from_str(v.expose()).map_err(|_| Diagnosis::Unauthorized)?;
                value.set_sensitive(true);
                r = r.header(*k, value);
            }
            let bytes = match body {
                Some(b) => {
                    r = r.header(header::CONTENT_TYPE, "application/json");
                    Bytes::from(b.to_string())
                }
                None => Bytes::new(),
            };
            let req = r.body(Full::new(bytes)).map_err(|_| Diagnosis::NotAllowed)?;
            let res = match sender.send_request(req).await {
                Ok(r) => r,
                // Die Gegenstelle hat die ruhende Verbindung geschlossen: einmal neu.
                Err(_) if !fresh => {
                    fresh = true;
                    sender = self.connect().await?;
                    continue;
                }
                Err(_) => return Err(Diagnosis::Unreachable),
            };
            let status = res.status();
            if status.is_redirection() {
                let to = res.headers().get(header::LOCATION).and_then(|l| l.to_str().ok()).and_then(|l| BaseUrl::parse(l.split(['?', '#']).next().unwrap_or_default()).ok());
                return Err(Diagnosis::Redirect(to.map_or("einer anderen Seite".into(), |b| BaseUrl { path: String::new(), ..b }.to_string())));
            }
            let bytes = Limited::new(res.into_body(), MAX_BODY).collect().await.map_err(|e| if e.is::<LengthLimitError>() { Diagnosis::TooLarge } else { Diagnosis::Unreachable })?.to_bytes();
            *conn = Some(sender);
            return Ok((status, bytes));
        }
    }
}

async fn open<I: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin + Send + 'static>(io: TokioIo<I>) -> Result<SendRequest<Full<Bytes>>, Diagnosis> {
    let (s, c) = handshake(io).await.map_err(|_| Diagnosis::Unreachable)?;
    tokio::spawn(async move {
        let _ = c.await;
    });
    Ok(s)
}

/// Fremde Texte für Meldungen.
pub(crate) fn short(s: &str) -> String {
    nodus_core::clean(s).chars().take(160).collect()
}

pub(crate) fn arr<'a>(v: &'a Value, k: &str) -> &'a [Value] {
    v.get(k).and_then(Value::as_array).map_or(&[], Vec::as_slice)
}

pub(crate) fn text<'a>(v: &'a Value, k: &str) -> &'a str {
    v.get(k).and_then(Value::as_str).unwrap_or_default()
}

pub(crate) type Shared = Arc<Client>;

#[cfg(test)]
mod tests {
    use super::*;

    fn client(base: &str, rules: &'static [Rule]) -> Client {
        let t = Target { base: BaseUrl::parse(base).unwrap(), pin: None, policy: Policy::with_loopback(), timeout: Duration::from_secs(2) };
        Client::new(t, rules, vec![("x-api-key", Secret::new("geheim-77"))])
    }

    #[test]
    fn urls() {
        for (s, want) in [("https://10.77.0.1/", "https://10.77.0.1"), ("http://Fels.lan:8080/a/b/", "http://fels.lan:8080/a/b"), ("https://[fd77::1]:8443", "https://[fd77::1]:8443"), ("https://fels:443", "https://fels")] {
            assert_eq!(BaseUrl::parse(s).unwrap().to_string(), want);
        }
        for s in ["fels", "ftp://fels", "https://a:b@fels", "https://fels?x=1", "https://", "https://fels:0", "https://fels:99999", "https://fe ls", "https://fels/%2e%2e", "file:///etc"] {
            assert!(BaseUrl::parse(s).is_err(), "{s}");
        }
    }

    #[test]
    fn only_listed_requests() {
        let c = client("http://10.77.0.1", &[("GET", "/v1/sites/{}/devices"), ("POST", "/graphql")]);
        assert!(c.permitted("GET", "/v1/sites/ab-1/devices") && c.permitted("POST", "/graphql"));
        for (m, p) in [("POST", "/v1/sites/a/devices"), ("DELETE", "/graphql"), ("GET", "/v1/sites/a/devices/x"), ("GET", "/v1/sites/../devices"), ("GET", "/v1/sites//devices"), ("GET", "/v1/sites/a%2fb/devices"), ("GET", "/v1/sites/a/devices?x"), ("PUT", "/v1/sites/a/devices")] {
            assert!(!c.permitted(m, p), "{m} {p}");
        }
    }

    #[test]
    fn secrets_stay_silent() {
        let c = client("http://10.77.0.1", &[]);
        assert!(!format!("{:?}{:?}", c.headers, c.target).contains("geheim"));
    }

    /// Antwortet auf jede Verbindung mit festem Text.
    async fn server(answer: &'static str) -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        tokio::spawn(async move {
            while let Ok((mut s, _)) = l.accept().await {
                let mut b = [0u8; 4096];
                let _ = s.read(&mut b).await;
                let _ = s.write_all(answer.as_bytes()).await;
            }
        });
        url
    }

    #[tokio::test]
    async fn answers() {
        for (a, code) in [
            ("HTTP/1.1 401 x\r\ncontent-length: 0\r\n\r\n", "unauthorized"),
            ("HTTP/1.1 403 x\r\ncontent-length: 0\r\n\r\n", "forbidden"),
            ("HTTP/1.1 404 x\r\ncontent-length: 0\r\n\r\n", "not_found"),
            ("HTTP/1.1 429 x\r\ncontent-length: 0\r\n\r\n", "rate_limited"),
            ("HTTP/1.1 500 x\r\ncontent-length: 0\r\n\r\n", "server"),
            ("HTTP/1.1 302 x\r\nlocation: https://10.77.0.9/Login?next=/x\r\ncontent-length: 0\r\n\r\n", "redirect"),
            ("HTTP/1.1 200 OK\r\ncontent-length: 13\r\n\r\n<html></html>", "not_json"),
            ("nicht http", "unreachable"),
        ] {
            let c = client(&server(a).await, &[("GET", "/x")]);
            let e = c.json("GET", "/x", &[], None).await.unwrap_err();
            assert_eq!(e.code(), code, "{a} {e:?}");
            assert!(!e.text().contains('<'));
        }
        let big: &'static str = Box::leak(format!("HTTP/1.1 200 OK\r\ncontent-length: 21000000\r\n\r\n{}", "x".repeat(21_000_000)).into_boxed_str());
        assert_eq!(client(&server(big).await, &[("GET", "/x")]).json("GET", "/x", &[], None).await.unwrap_err(), Diagnosis::TooLarge);
        let c = client(&server("HTTP/1.1 200 OK\r\ncontent-length: 7\r\n\r\n{\"a\":1}").await, &[("GET", "/x")]);
        assert_eq!(c.json("GET", "/x", &[("limit", "200")], None).await.unwrap()["a"], 1);
        assert_eq!(c.json("GET", "/y", &[], None).await.unwrap_err(), Diagnosis::NotAllowed);
        assert_eq!(c.json("GET", "/x", &[("a", "b&c")], None).await.unwrap_err(), Diagnosis::NotAllowed);
        let c = client("http://127.0.0.1:9", &[("GET", "/x")]);
        assert_eq!(c.json("GET", "/x", &[], None).await.unwrap_err().code(), "unreachable");
        assert_eq!(client("http://gibt-es-nicht.invalid", &[("GET", "/x")]).json("GET", "/x", &[], None).await.unwrap_err(), Diagnosis::Dns);
    }

    #[tokio::test]
    async fn certificates() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio_rustls::rustls::{crypto::ring, pki_types::PrivateKeyDer, ServerConfig};
        let k = rcgen::generate_simple_self_signed(vec!["localhost".into()]).unwrap();
        let der = k.cert.der().clone();
        let fp = tls::fingerprint(&der);
        let cfg = ServerConfig::builder_with_provider(Arc::new(ring::default_provider())).with_safe_default_protocol_versions().unwrap().with_no_client_auth().with_single_cert(vec![der], PrivateKeyDer::Pkcs8(k.signing_key.serialize_der().into())).unwrap();
        let acc = tokio_rustls::TlsAcceptor::from(Arc::new(cfg));
        let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = l.local_addr().unwrap().port();
        tokio::spawn(async move {
            while let Ok((s, _)) = l.accept().await {
                if let Ok(mut s) = acc.accept(s).await {
                    let mut b = [0u8; 4096];
                    let _ = s.read(&mut b).await;
                    let _ = s.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\n{}").await;
                }
            }
        });
        let mut c = client(&format!("https://localhost:{port}"), &[("GET", "/x")]);
        assert_eq!(c.json("GET", "/x", &[], None).await.unwrap_err(), Diagnosis::Untrusted { fingerprint: fp.clone() });
        c.target.pin = Some(fp.clone());
        assert!(c.json("GET", "/x", &[], None).await.is_ok());
        let mut c = client(&format!("https://localhost:{port}"), &[("GET", "/x")]);
        c.target.pin = Some("AA:BB".into());
        assert_eq!(c.json("GET", "/x", &[], None).await.unwrap_err(), Diagnosis::PinChanged { fingerprint: fp });
        // HTTPS gegen einen Dienst ohne TLS
        let plain = server("HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\n{}").await;
        assert_eq!(client(&plain.replace("http://", "https://"), &[("GET", "/x")]).json("GET", "/x", &[], None).await.unwrap_err().code(), "tls");
    }
}
