use nodus_core::Cidr;
use std::{net::IpAddr, path::PathBuf};

#[derive(Clone, Debug)]
pub struct Config {
    pub port: u16,
    pub data_dir: PathBuf,
    pub uid: u32,
    pub gid: u32,
    pub trusted_proxies: Vec<Cidr>,
    pub allowed_targets: Vec<Cidr>,
    pub secret_key: PathBuf,
    log: String,
    json: bool,
}

impl Config {
    pub fn from_env() -> Result<Self, String> {
        Self::from(|k| std::env::var(k).ok().map(|v| v.trim().to_string()).filter(|v| !v.is_empty()))
    }

    pub fn from(get: impl Fn(&str) -> Option<String>) -> Result<Self, String> {
        let num = |k: &str, d: u32| get(k).map_or(Ok(d), |v| v.parse::<u32>().map_err(|_| format!("{k}={v} ist keine Zahl.")));
        let nets = |k: &str| get(k).map_or(Ok(vec![]), |v| v.split(',').map(str::trim).filter(|s| !s.is_empty()).map(|s| net(k, s)).collect::<Result<Vec<_>, _>>());
        let port = num("NODUS_PORT", 8420)?;
        let log = get("NODUS_LOG").unwrap_or_else(|| "info".into());
        if !["error", "warn", "info", "debug"].contains(&log.as_str()) {
            return Err(format!("NODUS_LOG={log} ist unbekannt. Möglich: error, warn, info, debug."));
        }
        let format = get("NODUS_LOG_FORMAT").unwrap_or_else(|| "text".into());
        if !["text", "json"].contains(&format.as_str()) {
            return Err(format!("NODUS_LOG_FORMAT={format} ist unbekannt. Möglich: text, json."));
        }
        let data_dir: PathBuf = get("NODUS_DATA_DIR").unwrap_or_else(|| "/data".into()).into();
        Ok(Self {
            port: u16::try_from(port).ok().filter(|p| *p > 0).ok_or_else(|| format!("NODUS_PORT={port} ist kein gültiger Port."))?,
            secret_key: get("NODUS_SECRET_KEY_FILE").map_or_else(|| data_dir.join("secret.key"), Into::into),
            data_dir,
            uid: num("PUID", 99)?,
            gid: num("PGID", 100)?,
            trusted_proxies: nets("NODUS_TRUSTED_PROXIES")?,
            allowed_targets: nets("NODUS_ALLOWED_TARGETS")?,
            log,
            json: format == "json",
        })
    }

    pub fn init_log(&self) {
        let level = self.log.parse().unwrap_or(tracing::Level::INFO);
        let b = tracing_subscriber::fmt().with_max_level(level).with_target(false);
        if self.json { b.json().init() } else { b.with_ansi(false).init() }
    }

    pub fn trusts(&self, ip: IpAddr) -> bool {
        self.trusted_proxies.iter().any(|c| c.contains(ip))
    }
}

fn net(key: &str, s: &str) -> Result<Cidr, String> {
    let full = match s.parse::<IpAddr>() {
        Ok(IpAddr::V4(_)) => format!("{s}/32"),
        Ok(IpAddr::V6(_)) => format!("{s}/128"),
        Err(_) => s.to_string(),
    };
    full.parse().map_err(|_| format!("{key}: „{s}“ ist weder Adresse noch Netz."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn env() {
        let c = Config::from(|_| None).unwrap();
        assert_eq!((c.port, c.uid, c.gid), (8420, 99, 100));
        let c = Config::from(|k| (k == "NODUS_TRUSTED_PROXIES").then(|| "10.77.0.2, 10.77.9.0/24".into())).unwrap();
        assert!(c.trusts("10.77.0.2".parse().unwrap()) && c.trusts("10.77.9.7".parse().unwrap()) && !c.trusts("10.77.0.3".parse().unwrap()));
        for (k, v) in [("NODUS_PORT", "x"), ("NODUS_PORT", "0"), ("NODUS_PORT", "70000"), ("NODUS_LOG", "laut"), ("NODUS_TRUSTED_PROXIES", "proxy"), ("NODUS_ALLOWED_TARGETS", "netz"), ("PUID", "-1")] {
            assert!(Config::from(|x| (x == k).then(|| v.into())).unwrap_err().contains(k), "{k}");
        }
    }
}
