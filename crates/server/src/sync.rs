//! Abgleich im Hintergrund. Zeiten und Grenzen: docs/SYNCHRONIZATION.md.
use crate::{App, Shared};
use nodus_adapters::{BaseUrl, Diagnosis, Options, Report, Secret, Target};
use nodus_core::Snapshot;
use nodus_store::{now, Failure, Integration, RunResult};
use std::{
    collections::HashSet,
    sync::{Mutex, PoisonError},
    time::Duration,
};
use tokio::{sync::Semaphore, time::timeout};

/// Laufende Abgleiche: je Anbindung höchstens einer, insgesamt höchstens zwei.
pub struct Running {
    ids: Mutex<HashSet<i64>>,
    slots: Semaphore,
}

impl Default for Running {
    fn default() -> Self {
        Self { ids: Mutex::default(), slots: Semaphore::new(2) }
    }
}

struct Guard<'a>(&'a Running, i64);

impl Drop for Guard<'_> {
    fn drop(&mut self) {
        self.0.ids.lock().unwrap_or_else(PoisonError::into_inner).remove(&self.1);
    }
}

impl Running {
    fn enter(&self, id: i64) -> Option<Guard<'_>> {
        // Der Wächter darf erst nach der Sperre entstehen, sein Ende greift selbst danach.
        let free = self.ids.lock().unwrap_or_else(PoisonError::into_inner).insert(id);
        free.then(|| Guard(self, id))
    }
    pub fn active(&self, id: i64) -> bool {
        self.ids.lock().unwrap_or_else(PoisonError::into_inner).contains(&id)
    }
}

pub async fn run(app: Shared) {
    if let Err(e) = app.store.wake().await {
        tracing::warn!(error = %e, "Abgleich konnte nicht vorbereitet werden");
    }
    let mut tick = tokio::time::interval(Duration::from_secs(15));
    loop {
        tick.tick().await;
        match app.store.due().await {
            Ok(ids) => {
                for id in ids {
                    let app = app.clone();
                    tokio::spawn(async move { once(&app, id, "schedule").await });
                }
            }
            Err(e) => tracing::warn!(error = %e, "Fällige Abgleiche nicht lesbar"),
        }
    }
}

/// Grenzen je Art: einzelne Anfrage und ganzer Lauf.
fn limits(kind: &str) -> (Duration, Duration) {
    match kind {
        "unifi" => (Duration::from_secs(15), Duration::from_secs(90)),
        _ => (Duration::from_secs(15), Duration::from_secs(60)),
    }
}

fn target(app: &App, i: &Integration, request: Duration) -> Result<Target, Diagnosis> {
    Ok(Target { base: BaseUrl::parse(&i.base_url)?, pin: i.tls_pin.clone(), policy: app.policy.clone(), timeout: request })
}

fn options(i: &Integration) -> Options {
    serde_json::from_value(i.options.clone()).unwrap_or_default()
}

/// Anbindung mit geöffnetem Zugang. `None` heißt: es gab einen, aber der Schlüssel passt nicht.
async fn load(app: &App, id: i64) -> nodus_store::Result<(Integration, Option<Secret>)> {
    let (i, s) = app.store.with_secret(&app.vault, id).await?;
    let s = match s {
        Some(s) => Some(Secret::new(s.as_str())),
        None if i.has_secret || nodus_adapters::needs_secret(&i.kind) => None,
        None => Some(Secret::default()),
    };
    Ok((i, s))
}

/// Prüft eine Anbindung. Das Ergebnis enthält keine Namen und Adressen.
pub async fn check(app: &App, id: i64) -> nodus_store::Result<Report> {
    let (i, s) = load(app, id).await?;
    let r = match (s, target(app, &i, Duration::from_secs(10))) {
        (None, _) => Report::failed(&Diagnosis::NoSecret),
        (_, Err(d)) => Report::failed(&d),
        (Some(s), Ok(t)) => timeout(Duration::from_secs(45), nodus_adapters::check(&i.kind, t, &s, &options(&i))).await.unwrap_or_else(|_| Report::failed(&Diagnosis::Timeout)),
    };
    app.store.save_report(&i, &serde_json::to_value(&r)?, r.ok).await?;
    tracing::info!(integration = id, kind = %i.kind, ok = r.ok, diagnosis = r.diagnosis.unwrap_or("-"), "Anbindung geprüft");
    Ok(r)
}

async fn fetch(app: &App, i: &Integration, secret: Option<Secret>) -> Result<Snapshot, Diagnosis> {
    let (request, whole) = limits(&i.kind);
    let (s, t) = (secret.ok_or(Diagnosis::NoSecret)?, target(app, i, request)?);
    timeout(whole, nodus_adapters::fetch(&i.kind, t, &s, &options(i))).await.unwrap_or(Err(Diagnosis::Timeout))
}

/// Ein Abgleich. `false`, wenn gerade einer läuft oder die Prüfung fehlt.
pub async fn once(app: &App, id: i64, origin: &'static str) -> bool {
    let Some(_g) = app.running.enter(id) else { return false };
    let Ok(_slot) = app.running.slots.acquire().await else { return false };
    let Ok((i, secret)) = load(app, id).await else { return false };
    let off = i.kind == "duplicati" && !app.store.modules().await.is_ok_and(|m| m.get("backup") == Some(&true));
    if off || !i.passed || (origin == "schedule" && !i.enabled) {
        return false;
    }
    let started = now();
    let outcome = match fetch(app, &i, secret).await {
        Ok(snap) => {
            let gaps = snap.gaps.clone();
            match app.store.apply(id, snap).await {
                Ok(c) => {
                    tracing::info!(integration = id, kind = %i.kind, records = c.records, changed = c.changed + c.created + c.linked + c.gone, ms = now() - started, "Abgleich fertig");
                    let mut gaps = gaps;
                    if !c.waiting.is_empty() {
                        gaps.push("Auffällig viel fehlt auf einmal. Es wird erst nach weiteren Läufen übernommen.".into());
                    }
                    Ok((serde_json::to_value(&c).unwrap_or_default(), gaps))
                }
                Err(e) => Err(internal(id, &e)),
            }
        }
        Err(d) => {
            tracing::warn!(integration = id, kind = %i.kind, diagnosis = d.code(), "Abgleich gescheitert");
            Err(Failure { code: d.code().into(), text: d.text(), pause: d.pauses(), auth: d.is_auth() })
        }
    };
    if let Err(e) = app.store.finish_run(id, RunResult { started, origin, outcome }).await {
        tracing::error!(error = %e, integration = id, "Protokoll nicht geschrieben");
    }
    true
}

/// Einmaliges, ausdrücklich bestätigtes Auslesen der Unraid-Datenträger.
pub async fn disks(app: &App, id: i64) -> bool {
    let Some(_g) = app.running.enter(id) else { return false };
    let Ok(_slot) = app.running.slots.acquire().await else { return false };
    let Ok((i, secret)) = load(app, id).await else { return false };
    if i.kind != "unraid" || !i.passed {
        return false;
    }
    let started = now();
    let res = match (secret.ok_or(Diagnosis::NoSecret), target(app, &i, Duration::from_secs(15))) {
        (Ok(s), Ok(t)) => timeout(Duration::from_secs(60), nodus_adapters::fetch_disks(&i.kind, t, &s)).await.unwrap_or(Err(Diagnosis::Timeout)),
        (Err(d), _) | (_, Err(d)) => Err(d),
    };
    let outcome = match res {
        Ok(snap) => {
            let gaps = snap.gaps.clone();
            match app.store.apply(id, snap).await {
                Ok(c) => {
                    tracing::info!(integration = id, records = c.records, changed = c.changed + c.created + c.linked + c.gone, ms = now() - started, "Disks einmalig gelesen");
                    let mut gaps = gaps;
                    if !c.waiting.is_empty() {
                        gaps.push("Auffällig viel fehlt auf einmal. Es wird erst nach weiteren Läufen übernommen.".into());
                    }
                    Ok((serde_json::to_value(&c).unwrap_or_default(), gaps))
                }
                Err(e) => Err(internal(id, &e)),
            }
        }
        Err(d) => {
            tracing::warn!(integration = id, diagnosis = d.code(), "Disk-Abfrage gescheitert");
            Err(Failure { code: d.code().into(), text: d.text(), pause: false, auth: d.is_auth() })
        }
    };
    if let Err(e) = app.store.finish_run(id, RunResult { started, origin: "disks", outcome }).await {
        tracing::error!(error = %e, integration = id, "Protokoll nicht geschrieben");
    }
    true
}

fn internal(id: i64, e: &nodus_store::Error) -> Failure {
    tracing::error!(error = %e, integration = id, "Abgleich nicht gespeichert");
    Failure { code: "internal".into(), text: "Die Daten ließen sich nicht speichern. Einzelheiten stehen im Protokoll des Containers.".into(), pause: false, auth: false }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_run_is_refused_without_ending_the_first() {
        let r = Running::default();
        let a = r.enter(1);
        assert!(a.is_some());
        assert!(r.enter(1).is_none());
        assert!(r.active(1) && r.enter(2).is_some());
        drop(a);
        assert!(!r.active(1) && r.enter(1).is_some());
    }
}
