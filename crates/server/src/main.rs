mod api;
mod assets;
mod auth;
mod config;
mod error;
mod export;
mod health;
mod jobs;
mod privileges;
mod sync;
#[cfg(test)]
mod tests;

use config::Config;
use nodus_adapters::Policy;
use nodus_store::{Store, Vault};
use std::{net::SocketAddr, process::ExitCode, sync::Arc, time::Duration};
use tokio::sync::watch;

pub struct App {
    pub store: Store,
    pub vault: Vault,
    pub policy: Policy,
    pub running: sync::Running,
    pub config: Config,
    pub limiter: auth::Limiter,
    pub hashing: tokio::sync::Semaphore,
    pub hash_queue: tokio::sync::Semaphore,
    /// Vor der Anmeldung läuft höchstens eine Übertragung.
    pub setup_upload: tokio::sync::Semaphore,
    pub started: std::time::Instant,
    pub shutdown: watch::Receiver<bool>,
}

pub type Shared = Arc<App>;

impl App {
    pub fn new(store: Store, vault: Vault, policy: Policy, config: Config, shutdown: watch::Receiver<bool>) -> Shared {
        Arc::new(App { store, vault, policy, running: Default::default(), config, limiter: Default::default(), hashing: tokio::sync::Semaphore::new(2), hash_queue: tokio::sync::Semaphore::new(16), setup_upload: tokio::sync::Semaphore::new(1), started: std::time::Instant::now(), shutdown })
    }
}

fn main() -> ExitCode {
    let config = match Config::from_env() {
        Ok(c) => c,
        Err(e) => return fail(&e),
    };
    match std::env::args().nth(1).as_deref() {
        Some("healthcheck") => return health::check(config.port),
        Some("version" | "--version") => {
            println!("nodus-nx {}", env!("CARGO_PKG_VERSION"));
            return ExitCode::SUCCESS;
        }
        Some(x) => return fail(&format!("Unbekannter Befehl „{x}“. Möglich: healthcheck, version.")),
        None => {}
    }
    config.init_log();
    // Vor dem Start der Laufzeit, solange es nur einen Thread gibt.
    if let Err(e) = privileges::prepare(&config) {
        return fail(&e);
    }
    let rt = match tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build() {
        Ok(rt) => rt,
        Err(e) => return fail(&e.to_string()),
    };
    match rt.block_on(run(config)) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => fail(&e),
    }
}

fn fail(msg: &str) -> ExitCode {
    eprintln!("Nodus.nx kann nicht starten: {msg}");
    ExitCode::from(78)
}

async fn run(config: Config) -> Result<(), String> {
    let store = Store::open(&config.data_dir).await.map_err(|e| e.to_string())?;
    let vault = Vault::open(&config.secret_key).map_err(|e| format!("Schlüssel {} nicht nutzbar: {e}", config.secret_key.display()))?;
    store.renew_secrets(&vault).await.map_err(|e| e.to_string())?;
    let locked = store.locked(&vault).await.map_err(|e| e.to_string())?;
    if !locked.is_empty() {
        tracing::warn!(count = locked.len(), "Der Schlüssel passt nicht zu gespeicherten Zugängen. Sie müssen neu eingegeben werden.");
    }
    let policy = Policy::new(config.allowed_targets.clone());
    privileges::own_modes(&config.data_dir);
    let listener = tokio::net::TcpListener::bind((std::net::Ipv6Addr::UNSPECIFIED, config.port)).await;
    let listener = match listener {
        Ok(l) => l,
        // Ohne IPv6 im Container.
        Err(_) => tokio::net::TcpListener::bind((std::net::Ipv4Addr::UNSPECIFIED, config.port)).await.map_err(|e| format!("Port {} ist nicht nutzbar: {e}", config.port))?,
    };
    let (stop, stopped) = watch::channel(false);
    let app = App::new(store, vault, policy, config, stopped.clone());
    let jobs = [tokio::spawn(jobs::run(app.clone())), tokio::spawn(sync::run(app.clone()))];
    tracing::info!(version = env!("CARGO_PKG_VERSION"), port = app.config.port, "Nodus.nx ist bereit");
    let mut drain = stopped;
    let server = axum::serve(listener, api::router(app.clone()).into_make_service_with_connect_info::<SocketAddr>()).with_graceful_shutdown(async move {
        signal().await;
        tracing::info!("Nodus.nx wird beendet");
        let _ = stop.send(true);
    });
    tokio::select! {
        r = server => r.map_err(|e| e.to_string())?,
        _ = async {
            let _ = drain.wait_for(|s| *s).await;
            tokio::time::sleep(Duration::from_secs(10)).await;
        } => {}
    }
    jobs.iter().for_each(|j| j.abort());
    app.store.close().await;
    Ok(())
}

async fn signal() {
    use tokio::signal::unix::{signal, SignalKind};
    let term = async {
        match signal(SignalKind::terminate()) {
            Ok(mut s) => {
                s.recv().await;
            }
            Err(_) => std::future::pending().await,
        }
    };
    tokio::select! {
        _ = term => {}
        _ = tokio::signal::ctrl_c() => {}
    }
}
