//! Duplicati über die REST-API v1. Felder: docs/API_CAPABILITIES.md.
//! Es gibt keinen Nur-Lese-Zugang. Deshalb kennt dieser Adapter nur Anmelden und Lesen.
use crate::{
    client::{arr, short, text},
    unraid::{connection, version},
    Client, Diagnosis, Report, Rule, Secret, State, Target,
};
use nodus_core::{clean, time, Job, Snapshot};
use serde_json::{json, Value};

pub const RULES: &[Rule] = &[("POST", "/api/v1/auth/login"), ("GET", "/api/v1/backups"), ("GET", "/api/v1/systeminfo")];

/// Meldet sich an und behält nur den kurzlebigen Schlüssel im Speicher.
async fn login(t: Target, password: &Secret) -> Result<Client, Diagnosis> {
    let mut c = Client::new(t, RULES, vec![]);
    let v = c.json("POST", "/api/v1/auth/login", &[], Some(&json!({"Password": password.expose(), "RememberMe": false}))).await?;
    let token = text(&v, "AccessToken");
    if token.is_empty() {
        return Err(Diagnosis::Format("AccessToken fehlt".into()));
    }
    c.set_header("authorization", Secret::new(format!("Bearer {token}")));
    Ok(c)
}

async fn jobs(c: &Client) -> Result<Vec<Job>, Diagnosis> {
    let v = c.json("GET", "/api/v1/backups", &[], None).await?;
    let l = v.as_array().ok_or_else(|| Diagnosis::Format("keine Liste".into()))?;
    Ok(l.iter().filter_map(job).collect())
}

pub async fn fetch(t: Target, password: &Secret) -> Result<Snapshot, Diagnosis> {
    let c = login(t, password).await?;
    Ok(Snapshot { jobs: Some(jobs(&c).await?), ..Default::default() })
}

const DAYS: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];

fn job(x: &Value) -> Option<Job> {
    let b = &x["Backup"];
    let id = text(b, "ID");
    if id.is_empty() || b["IsTemporary"].as_bool() == Some(true) {
        return None;
    }
    let some = |s: &str| Some(clean(s)).filter(|s| !s.is_empty());
    let meta = |k: &str| b["Metadata"].get(k).and_then(Value::as_str).unwrap_or_default();
    let number = |k: &str| meta(k).parse::<i64>().ok().filter(|n| *n >= 0);
    let s = &x["Schedule"];
    let mut days: Vec<u8> = arr(s, "AllowedDays").iter().filter_map(Value::as_str).filter_map(|d| DAYS.iter().position(|x| d.to_lowercase().starts_with(x))).map(|n| n as u8).collect();
    days.sort();
    days.dedup();
    Some(Job {
        key: clean(id),
        name: some(text(b, "Name")).unwrap_or_else(|| format!("Job {}", clean(id))),
        description: some(text(b, "Description")),
        enabled: b["Enabled"].as_bool().unwrap_or(true),
        next: time::parse(text(s, "Time")),
        repeat: some(text(s, "Repeat")),
        days,
        keep: keep(b),
        // Vom Ziel bleibt nur die Art, der Rest kann Zugangsdaten enthalten.
        target: text(b, "TargetURL").split_once("://").map(|(p, _)| p.to_lowercase()).filter(|p| !p.is_empty() && p.len() <= 20 && p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')),
        started: time::parse(meta("LastBackupStarted")).or_else(|| time::parse(meta("LastBackupDate"))),
        finished: time::parse(meta("LastBackupFinished")),
        duration: time::span(meta("LastBackupDuration")),
        source_size: number("SourceFilesSize"),
        source_files: number("SourceFilesCount"),
        target_size: number("TargetFilesSize"),
        versions: number("BackupListCount").or_else(|| number("TargetFilesetsCount")),
        error_at: time::parse(meta("LastErrorDate")),
        error: some(&short(&redact(meta("LastErrorMessage")))),
    })
}

/// Fehlertexte nennen manchmal das Ziel samt Zugang. Ab einer Adresse fällt der Rest der Zeile weg, dazu alles, was nach Zugang oder Gegenstelle aussieht.
fn redact(s: &str) -> String {
    let line = |l: &str| {
        let (l, cut) = match l.find("://").into_iter().chain(l.find("\\\\")).min() {
            Some(i) => (&l[..i], true),
            None => (l, false),
        };
        let word = |w: &str| {
            let t = w.trim_matches(|c: char| !c.is_alphanumeric());
            let low = t.to_lowercase();
            let key = low.split_once(['=', ':']).is_some_and(|(k, _)| ["pass", "key", "secret", "token", "auth", "user", "account", "sig"].iter().any(|x| k.contains(x)));
            let port = t.rsplit_once(':').is_some_and(|(h, p)| h.contains(|c: char| c.is_ascii_alphabetic()) && !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
            let host = t.contains('@') || t.parse::<std::net::IpAddr>().is_ok() || t.parse::<std::net::SocketAddr>().is_ok();
            if key || port || host { "…".to_string() } else { w.to_string() }
        };
        let mut out: Vec<String> = l.split_whitespace().map(word).collect();
        if cut {
            out.push("…".into());
        }
        out.join(" ")
    };
    s.lines().map(line).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ")
}

/// Nur drei Einstellungen werden gelesen, alle anderen können geheim sein.
fn keep(b: &Value) -> Option<String> {
    let get = |k: &str| arr(b, "Settings").iter().find(|s| text(s, "Name").trim_start_matches('-') == k).map(|s| text(s, "Value")).filter(|v| !v.is_empty());
    if let Some(n) = get("keep-versions").and_then(|v| v.parse::<u32>().ok()).filter(|n| *n > 0) {
        return Some(format!("{n} {}", if n == 1 { "Version" } else { "Versionen" }));
    }
    if let Some(t) = get("keep-time").and_then(period) {
        return Some(t);
    }
    let rules: Vec<String> = get("retention-policy")?.split(',').filter_map(|r| {
        let (how_long, every) = r.trim().split_once(':')?;
        let every = match every {
            "1D" => "täglich".to_string(),
            "1W" => "wöchentlich".into(),
            "1M" => "monatlich".into(),
            "1Y" => "jährlich".into(),
            "U" => "alle".into(),
            e => format!("alle {}", period(e)?),
        };
        Some(if how_long == "U" { format!("danach {every}") } else { format!("{} {every}", period(how_long)?) })
    }).collect();
    (!rules.is_empty()).then(|| rules.join(", "))
}

/// `12M` wird `12 Monate`.
fn period(s: &str) -> Option<String> {
    let s = s.trim();
    let unit = s.chars().last()?;
    let n: u32 = s.get(..s.len() - unit.len_utf8())?.parse().ok()?;
    let (one, many) = match unit {
        's' => ("Sekunde", "Sekunden"),
        'm' => ("Minute", "Minuten"),
        'h' => ("Stunde", "Stunden"),
        'D' => ("Tag", "Tage"),
        'W' => ("Woche", "Wochen"),
        'M' => ("Monat", "Monate"),
        'Y' => ("Jahr", "Jahre"),
        _ => return None,
    };
    Some(format!("{n} {}", if n == 1 { one } else { many }))
}

pub async fn check(t: Target, password: &Secret) -> Report {
    let mut r = Report::default();
    let (base, pinned) = (t.base.clone(), t.pin.is_some());
    let read = async {
        let c = login(t, password).await?;
        let jobs = jobs(&c).await?;
        let info = c.json("GET", "/api/v1/systeminfo", &[], None).await?;
        Ok::<_, Diagnosis>((jobs, info))
    };
    let (jobs, info) = match read.await {
        Ok(x) => x,
        Err(e) => {
            r.fail(&e);
            return r.finish();
        }
    };
    connection(&mut r, &base, pinned);
    let v = clean(text(&info, "ServerVersion"));
    let old = version(&v) < (2, 1);
    r.version = Some(format!("Duplicati {v}"));
    r.add("version", "Version", if old { State::Warn } else { State::Ok }, format!("Duplicati {v}{}", if old { ". Vorausgesetzt ist 2.1 oder neuer" } else { "" }));
    let n = |f: &dyn Fn(&Job) -> bool| jobs.iter().filter(|j| f(j)).count();
    r.add("jobs", "Jobs", State::Ok, format!("{} gemeldet, {} mit Zeitplan, {} mit bekanntem letzten Lauf, {} mit Aufbewahrung", jobs.len(), n(&|j| j.next.is_some()), n(&|j| j.finished.is_some()), n(&|j| j.keep.is_some())));
    r.add("access", "Rechte", State::Info, "Duplicati kennt keinen Nur-Lese-Zugang. Nodus.nx kann nur anmelden, Jobs und Version lesen, andere Anfragen gibt es im Programm nicht.");
    r.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_jobs_without_secrets() {
        let j = job(&json!({"Backup": {"ID": "3", "Name": "Fotos", "Description": "", "Enabled": true, "IsTemporary": false, "TargetURL": "webdavs://ziel.invalid/x?auth-password=geheim-77", "DBPath": "/data/x", "Sources": ["/mnt/privat"],
            "Settings": [{"Name": "passphrase", "Value": "geheim-78"}, {"Name": "--retention-policy", "Value": "1W:1D,4W:1W,12M:1M"}],
            "Metadata": {"LastBackupStarted": "20261203T030000Z", "LastBackupFinished": "20261203T032213Z", "LastBackupDuration": "00:22:13.5", "SourceFilesSize": "1000", "TargetFilesSize": "700", "BackupListCount": "9", "LastErrorDate": "20261101T030000Z", "LastErrorMessage": "Zeit\nüberschritten webdavs://konto:geheim-79@ziel.invalid"}},
            "Schedule": {"ID": 1, "Time": "2026-12-04T03:00:00Z", "Repeat": "1D", "LastRun": "2026-12-03T03:00:00Z", "AllowedDays": ["sun", "mon", "mon"]}})).unwrap();
        assert_eq!((j.key.as_str(), j.name.as_str(), j.target.as_deref(), j.repeat.as_deref(), j.days.as_slice()), ("3", "Fotos", Some("webdavs"), Some("1D"), &[0u8, 6][..]));
        assert_eq!((j.duration, j.versions, j.keep.as_deref()), (Some(1333), Some(9), Some("1 Woche täglich, 4 Wochen wöchentlich, 12 Monate monatlich")));
        assert_eq!((j.error.as_deref(), j.next.unwrap() - j.started.unwrap()), (Some("Zeit überschritten webdavs …"), 86_400_000));
        let s = serde_json::to_string(&j).unwrap();
        assert!(!s.contains("geheim") && !s.contains("privat") && !s.contains("invalid"), "{s}");
    }

    #[test]
    fn error_text_is_redacted() {
        let t = redact("Fehler bei ftp://u:mein geheimnis@ziel.example/x jetzt\nPfad \\\\turm\\ablage nein\nauth-password=abc Host 10.77.0.5 und turm.example:22 oder [fd00::1]:22 von ich@turm um 12:30 Uhr");
        for bad in ["geheimnis", "ziel", "ablage", "abc", "10.77", "turm", "fd00", "u:mein"] {
            assert!(!t.contains(bad), "{bad}: {t}");
        }
        assert!(t.starts_with("Fehler bei ") && t.contains("um 12:30 Uhr"), "{t}");
    }

    #[test]
    fn retention_and_gaps() {
        let k = |n: &str, v: &str| keep(&json!({"Settings": [{"Name": n, "Value": v}]}));
        assert_eq!((k("keep-versions", "3").as_deref(), k("keep-time", "6M").as_deref(), k("passphrase", "x")), (Some("3 Versionen"), Some("6 Monate"), None));
        assert_eq!(k("retention-policy", "7D:U,U:1M").as_deref(), Some("7 Tage alle, danach monatlich"));
        let j = job(&json!({"Backup": {"ID": "4", "Name": "Leer"}, "Schedule": null})).unwrap();
        assert!(j.next.is_none() && j.days.is_empty() && j.finished.is_none() && j.target.is_none() && j.enabled);
        assert!(job(&json!({"Backup": {"ID": "5", "IsTemporary": true}})).is_none());
        assert!(RULES.iter().all(|r| r.0 == "GET" || r.1 == "/api/v1/auth/login"));
    }
}
