//! Datenbank, Migrationen und Sicherung.
mod auth;
mod backup;
pub mod date;
mod dump;
mod entity;
mod error;
mod history;
mod integration;
mod jobs;
mod load;
mod merge;
mod misc;
mod network;
mod pages;
mod smart;
mod sync;
mod vault;

pub use auth::{Session, SessionInfo};
pub use backup::BackupInfo;
pub use entity::{AddressInput, Bulk, EntityInput, FieldInfo, InterfaceInput};
pub use error::{Error, Result};
pub use history::{Change, ChangeQuery};
pub use integration::{backoff, Failure, Integration, IntegrationInput, RunResult, SyncRun};
pub use jobs::{BackupJob, BackupJobInput, BackupRun};
pub use pages::{Page, PageInput};
pub use smart::{parse_eu_date, SmartResult, SmartTest, SmartTestInput};
pub use sync::{Case, Counts, TIDY_MS};
pub use vault::Vault;
pub use merge::{Clash, LinkInfo};
pub use misc::{CustomFieldInput, View, ViewInput};
pub use network::{NetworkInput, RangeInput};

use nodus_core::Inventory;
use sqlx::{
    migrate::{Migrate, Migrator},
    sqlite::{SqliteConnectOptions, SqliteJournalMode, SqlitePoolOptions, SqliteSynchronous},
    SqlitePool, Transaction,
};
use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::sync::{broadcast, Mutex, RwLock};

static MIGRATOR: Migrator = sqlx::migrate!("./migrations");
pub(crate) type Tx = Transaction<'static, sqlx::Sqlite>;

/// Höchstes Alter der Momentaufnahme.
const SNAPSHOT_MS: i64 = 5 * 60_000;

pub fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64)
}

/// Zugang zur Datenbank. Die Momentaufnahme wird nach jeder Änderung verworfen und beim nächsten Lesen neu gebaut.
pub struct Store {
    dir: PathBuf,
    pool: RwLock<SqlitePool>,
    /// Mit Stand und Zeitpunkt: Ob Beobachtungen noch aktuell sind, hängt auch von der Zeit ab.
    snapshot: RwLock<Option<(u64, i64, Arc<Inventory>)>>,
    revision: AtomicU64,
    events: broadcast::Sender<u64>,
    /// Schreiber nacheinander, damit SQLite nie auf Sperren wartet.
    writer: Mutex<()>,
}

impl Store {
    pub async fn open(dir: &Path) -> Result<Self> {
        let db = dir.join("nodus.db");
        Self::sweep(dir).await;
        if db.exists() && backup::pending_migration(&db).await? {
            let f = backup::snapshot_file(&db, dir, "migration", None).await?;
            tracing::info!(file = %f, "Sicherung vor Migration erstellt");
        }
        let pool = connect(&db).await?;
        Ok(Self {
            dir: dir.into(),
            pool: RwLock::new(pool),
            snapshot: RwLock::new(None),
            revision: AtomicU64::new(1),
            events: broadcast::channel(16).0,
            writer: Mutex::new(()),
        })
    }
    pub(crate) fn db_path(&self) -> PathBuf {
        self.dir.join("nodus.db")
    }
    pub(crate) async fn pool(&self) -> SqlitePool {
        self.pool.read().await.clone()
    }
    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::SeqCst)
    }
    /// Meldet jede Änderung am Bestand.
    pub fn subscribe(&self) -> broadcast::Receiver<u64> {
        self.events.subscribe()
    }
    pub(crate) fn touched(&self) {
        let r = self.revision.fetch_add(1, Ordering::SeqCst) + 1;
        let _ = self.events.send(r);
    }
    pub async fn inventory(&self) -> Result<Arc<Inventory>> {
        loop {
            let rev = self.revision();
            if let Some((r, at, inv)) = &*self.snapshot.read().await
                && *r == rev
                && now() - at < SNAPSHOT_MS
            {
                return Ok(inv.clone());
            }
            let inv = Arc::new(load::read(&self.pool().await).await?);
            // Während des Lesens geändert: neu lesen.
            if self.revision() == rev {
                *self.snapshot.write().await = Some((rev, now(), inv.clone()));
                return Ok(inv);
            }
        }
    }
    pub async fn ping(&self) -> Result<()> {
        sqlx::query("SELECT 1").execute(&self.pool().await).await?;
        Ok(())
    }
    pub async fn close(&self) {
        self.pool().await.close().await;
    }
}

pub(crate) fn options(db: &Path) -> SqliteConnectOptions {
    SqliteConnectOptions::new()
        .filename(db)
        .journal_mode(SqliteJournalMode::Wal)
        .synchronous(SqliteSynchronous::Normal)
        .foreign_keys(true)
        // Zwischenergebnisse nie auf Platte: das Dateisystem des Containers ist schreibgeschützt.
        .pragma("temp_store", "MEMORY")
        .busy_timeout(Duration::from_secs(5))
}

pub(crate) async fn connect(db: &Path) -> Result<SqlitePool> {
    let pool = SqlitePoolOptions::new().max_connections(4).connect_with(options(db).create_if_missing(true)).await?;
    let mode: String = sqlx::query_scalar("PRAGMA journal_mode").fetch_one(&pool).await?;
    if mode != "wal" {
        return Err(Error::Invalid { field: None, message: "Das Dateisystem unterstützt die nötigen Sperren nicht. Bitte ein lokales Verzeichnis verwenden, kein Netzlaufwerk.".into() });
    }
    MIGRATOR.run(&pool).await.map_err(|e| Error::Migration(e.to_string()))?;
    sync::reconcile(&pool).await?;
    Ok(pool)
}

/// Stand der Datenbank in Migrationen, `None` wenn keine Nodus-Datenbank.
pub(crate) async fn schema_version(conn: &mut sqlx::SqliteConnection) -> Result<Option<i64>> {
    let table: Option<String> = sqlx::query_scalar("SELECT name FROM sqlite_master WHERE type='table' AND name='_sqlx_migrations'").fetch_optional(&mut *conn).await?;
    if table.is_none() {
        return Ok(None);
    }
    Ok(conn.list_applied_migrations("_sqlx_migrations").await.map_err(|e| Error::Migration(e.to_string()))?.iter().map(|m| m.version).max())
}

pub(crate) fn newest_schema() -> i64 {
    MIGRATOR.iter().map(|m| m.version).max().unwrap_or(0)
}
