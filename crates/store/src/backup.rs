use crate::{integration::{open_row, SEALED}, vault, connect, newest_schema, options, schema_version, Error, Result, Store, Vault};
use serde::Serialize;
use sha2::{Digest, Sha256};
use sqlx::{AssertSqlSafe, Connection, Row, SqliteConnection, SqlitePool};
use std::path::{Path, PathBuf};
use tokio::io::AsyncReadExt;

#[derive(Serialize, Debug)]
pub struct BackupInfo {
    pub name: String,
    pub size: u64,
    pub at: i64,
    /// manual, daily, migration, restore
    pub kind: String,
    pub sha256: Option<String>,
}

pub(crate) async fn pending_migration(db: &Path) -> Result<bool> {
    let mut c = SqliteConnection::connect_with(&options(db)).await?;
    let v = schema_version(&mut c).await?;
    c.close().await?;
    match v {
        Some(v) if v > newest_schema() => Err(Error::Migration("Die Datenbank stammt von einer neueren Version. Bitte das neuere Image verwenden oder eine ältere Sicherung wiederherstellen.".into())),
        Some(v) => Ok(v < newest_schema()),
        None => Ok(false),
    }
}

fn stamp() -> String {
    let (y, m, d, h, mi, s) = crate::date::parts(crate::now());
    format!("{y:04}{m:02}{d:02}-{h:02}{mi:02}{s:02}")
}

/// Sicherung mit Zugangsdaten: eigener Tresor und Passwort.
pub(crate) struct Seal<'a> {
    pub vault: &'a Vault,
    pub password: &'a str,
}

/// Konsistente Kopie im laufenden Betrieb, geprüft, ohne Sitzungen und ohne lesbare Zugangsdaten.
pub(crate) async fn snapshot_file(db: &Path, dir: &Path, kind: &str, seal: Option<Seal<'_>>) -> Result<String> {
    let out = dir.join("backups");
    tokio::fs::create_dir_all(&out).await?;
    let mut name = format!("nodus-{}-{kind}.db", stamp());
    for i in 2.. {
        if !out.join(&name).exists() {
            break;
        }
        name = format!("nodus-{}-{kind}-{i}.db", stamp());
    }
    let tmp = out.join(format!("{name}.part"));
    let _ = tokio::fs::remove_file(&tmp).await;
    let made = async {
        let mut c = SqliteConnection::connect_with(&options(db)).await?;
        sqlx::query("VACUUM INTO ?").bind(tmp.to_string_lossy().into_owned()).execute(&mut c).await?;
        c.close().await?;
        let mut c = SqliteConnection::connect_with(&options(&tmp).journal_mode(sqlx::sqlite::SqliteJournalMode::Delete)).await?;
        sqlx::query("PRAGMA secure_delete = ON").execute(&mut c).await?;
        sqlx::query("DELETE FROM session").execute(&mut c).await?;
        sqlx::query("DELETE FROM setting WHERE key = 'sealed'").execute(&mut c).await?;
        // Vor Schema 2 gibt es keine Zugangsdaten.
        if sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM sqlite_master WHERE name = 'integration'").fetch_one(&mut c).await? > 0 {
            reseal(&mut c, seal).await?;
        }
        integrity(&mut c).await?;
        c.close().await?;
        let sum = sha256(&tmp).await?;
        tokio::fs::write(out.join(format!("{name}.sha256")), format!("{sum}  {name}\n")).await?;
        tokio::fs::rename(&tmp, out.join(&name)).await?;
        Ok::<_, Error>(())
    }
    .await;
    if made.is_err() {
        let _ = tokio::fs::remove_file(&tmp).await;
    }
    made.map(|_| name)
}

/// Entfernt Zugangsdaten oder verschlüsselt sie mit dem Passwort der Sicherung neu.
async fn reseal(c: &mut SqliteConnection, seal: Option<Seal<'_>>) -> Result<()> {
    let Some(s) = seal else {
        sqlx::query("UPDATE integration SET secret = NULL").execute(&mut *c).await?;
        return Ok(());
    };
    let salt = vault::random::<16>()?;
    let key = derive(s.password, &salt).await?;
    for r in sqlx::query(SEALED).fetch_all(&mut *c).await? {
        let (ctx, plain) = open_row(s.vault, &r);
        let sealed = match plain {
            Some(p) => Some(key.seal(&ctx, &p)?),
            None => None,
        };
        sqlx::query("UPDATE integration SET secret = ? WHERE id = ?").bind(sealed).bind(r.get::<i64, _>(0)).execute(&mut *c).await?;
    }
    let mark = serde_json::json!({"salt": salt.iter().map(|b| format!("{b:02x}")).collect::<String>(), "check": hex(&key.seal("sealed", "nodus")?)});
    sqlx::query("INSERT INTO setting (key, value) VALUES ('sealed', ?)").bind(mark.to_string()).execute(&mut *c).await?;
    Ok(())
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect()
}

async fn derive(password: &str, salt: &[u8]) -> Result<Vault> {
    let (p, s) = (zeroize::Zeroizing::new(password.to_string()), salt.to_vec());
    tokio::task::spawn_blocking(move || Vault::from_password(&p, &s)).await.map_err(|e| Error::Io(std::io::Error::other(e)))?
}

async fn integrity(c: &mut SqliteConnection) -> Result<()> {
    let r: String = sqlx::query_scalar("PRAGMA integrity_check").fetch_one(&mut *c).await?;
    if r == "ok" { Ok(()) } else { Err(Error::invalid("file", "Die Sicherung ist beschädigt.")) }
}

async fn sha256(p: &Path) -> Result<String> {
    let p = p.to_path_buf();
    tokio::task::spawn_blocking(move || {
        let mut h = Sha256::new();
        std::io::copy(&mut std::fs::File::open(p)?, &mut h)?;
        Ok(format!("{:x}", h.finalize()))
    })
    .await
    .map_err(|e| Error::Io(std::io::Error::other(e)))?
}

fn valid_name(name: &str) -> bool {
    name.starts_with("nodus-") && name.ends_with(".db") && name.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.')) && !name.contains("..")
}

/// Prüft Format, Version und Unversehrtheit einer Datei, ohne sie zu verändern.
async fn check(p: &Path) -> Result<()> {
    let bad = |_| Error::invalid("file", "Das ist keine Sicherung von Nodus.nx.");
    let mut head = [0; 16];
    let read = tokio::fs::File::open(p).await?.read_exact(&mut head).await;
    if read.is_err() || head != *b"SQLite format 3\0" {
        return Err(Error::invalid("file", "Das ist keine Sicherung von Nodus.nx."));
    }
    let sum = tokio::fs::read_to_string(format!("{}.sha256", p.display())).await.ok();
    if let Some(want) = sum.as_deref().and_then(|s| s.split(' ').next())
        && want != sha256(p).await?
    {
        return Err(Error::invalid("file", "Die Sicherung passt nicht zu ihrer Prüfsumme."));
    }
    let mut c = SqliteConnection::connect_with(&options(p).read_only(true).journal_mode(sqlx::sqlite::SqliteJournalMode::Delete)).await.map_err(bad)?;
    let v = schema_version(&mut c).await.map_err(|_| Error::invalid("file", "Das ist keine Sicherung von Nodus.nx."))?;
    let users: Option<i64> = sqlx::query_scalar("SELECT COUNT(*) FROM user").fetch_one(&mut c).await.ok();
    integrity(&mut c).await?;
    c.close().await?;
    match (v, users) {
        (None, _) | (_, None | Some(0 | 2..)) => Err(Error::invalid("file", "Das ist keine Sicherung von Nodus.nx.")),
        (Some(v), _) if v > newest_schema() => Err(Error::invalid("file", "Die Sicherung stammt von einer neueren Version von Nodus.nx.")),
        _ => Ok(()),
    }
}

type Schema = Vec<(String, String, Option<String>)>;

async fn schema(db: &SqlitePool) -> Result<Schema> {
    Ok(sqlx::query_as("SELECT type, name, sql FROM sqlite_master WHERE name NOT LIKE 'sqlite\\_%' ESCAPE '\\' ORDER BY type, name").fetch_all(db).await?)
}

/// Eine Sicherung bringt genau das eigene Schema mit, keine fremden Tabellen und keine Auslöser.
async fn same_schema(db: &SqlitePool, fresh: &Path) -> Result<()> {
    let own = connect(fresh).await?;
    let want = schema(&own).await;
    own.close().await;
    if want? == schema(db).await? { Ok(()) } else { Err(Error::invalid("file", "Der Aufbau der Datenbank stimmt nicht mit Nodus.nx überein.")) }
}

async fn unseal(db: &SqlitePool, unlock: Option<(&Vault, &str)>) -> Result<()> {
    let mark: Option<String> = sqlx::query_scalar("SELECT value FROM setting WHERE key = 'sealed'").fetch_optional(db).await?;
    if let (Some(mark), Some((vault, password))) = (&mark, unlock.filter(|u| !u.1.is_empty())) {
        let m: serde_json::Value = serde_json::from_str(mark)?;
        let part = |k: &str| m[k].as_str().and_then(unhex).ok_or_else(|| Error::invalid("file", "Die Sicherung ist beschädigt."));
        let key = derive(password, &part("salt")?).await?;
        if key.open_sealed("sealed", &part("check")?).is_none() {
            return Err(Error::invalid("password", "Das Passwort passt nicht zu dieser Sicherung."));
        }
        for r in sqlx::query(SEALED).fetch_all(db).await? {
            let (ctx, plain) = open_row(&key, &r);
            let sealed = match plain {
                Some(p) => Some(vault.seal(&ctx, &p)?),
                None => None,
            };
            sqlx::query("UPDATE integration SET secret = ? WHERE id = ?").bind(sealed).bind(r.get::<i64, _>(0)).execute(db).await?;
        }
    } else {
        sqlx::query("UPDATE integration SET secret = NULL").execute(db).await?;
    }
    sqlx::query("DELETE FROM setting WHERE key = 'sealed'").execute(db).await?;
    // Nach einer Wiederherstellung wird erst geprüft, dann abgeglichen.
    sqlx::query("UPDATE integration SET passed = 0, state = 'new', next_run = NULL").execute(db).await?;
    Ok(())
}

impl Store {
    fn backups_dir(&self) -> PathBuf {
        self.dir.join("backups")
    }

    pub fn backup_path(&self, name: &str) -> Result<PathBuf> {
        let p = self.backups_dir().join(name);
        if valid_name(name) && p.is_file() { Ok(p) } else { Err(Error::NotFound) }
    }

    pub async fn backups(&self) -> Result<Vec<BackupInfo>> {
        let mut out = vec![];
        let Ok(mut rd) = tokio::fs::read_dir(self.backups_dir()).await else { return Ok(out) };
        while let Some(e) = rd.next_entry().await? {
            let name = e.file_name().to_string_lossy().into_owned();
            if !valid_name(&name) {
                continue;
            }
            let m = e.metadata().await?;
            let at = m.modified()?.duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis() as i64);
            let sha256 = tokio::fs::read_to_string(self.backups_dir().join(format!("{name}.sha256"))).await.ok().and_then(|s| s.split(' ').next().map(Into::into));
            let kind = name.trim_end_matches(".db").split('-').nth(3).unwrap_or("manual").to_string();
            out.push(BackupInfo { size: m.len(), at, kind, sha256, name });
        }
        out.sort_by(|a, b| b.name.cmp(&a.name));
        Ok(out)
    }

    pub async fn backup(&self, kind: &str) -> Result<String> {
        snapshot_file(&self.db_path(), &self.dir, kind, None).await
    }

    /// Sicherung, die auch Zugangsdaten enthält.
    pub async fn backup_sealed(&self, vault: &Vault, password: &str) -> Result<String> {
        if password.chars().count() < 12 {
            return Err(Error::invalid("password", "Mindestens 12 Zeichen."));
        }
        snapshot_file(&self.db_path(), &self.dir, "sealed", Some(Seal { vault, password })).await
    }

    pub async fn delete_backup(&self, name: &str) -> Result<()> {
        let p = self.backup_path(name)?;
        tokio::fs::remove_file(&p).await?;
        let _ = tokio::fs::remove_file(self.backups_dir().join(format!("{name}.sha256"))).await;
        Ok(())
    }

    /// Behält die neuesten `keep` täglichen Sicherungen, andere Arten bleiben unberührt.
    pub async fn trim_backups(&self, keep: usize) -> Result<()> {
        for b in self.backups().await?.into_iter().filter(|b| b.kind == "daily").skip(keep.max(1)) {
            self.delete_backup(&b.name).await?;
        }
        Ok(())
    }

    /// Ort für eine hochgeladene Sicherung, muss im Datenverzeichnis liegen.
    pub fn upload_path(&self, name: &str) -> PathBuf {
        self.dir.join(format!("restore.{name}.upload"))
    }

    /// Räumt auf, was ein Abbruch liegen ließ.
    pub(crate) async fn sweep(dir: &Path) {
        let Ok(mut rd) = tokio::fs::read_dir(dir).await else { return };
        while let Ok(Some(e)) = rd.next_entry().await {
            let n = e.file_name().to_string_lossy().into_owned();
            if n.starts_with("restore.") && (n.ends_with(".upload") || n.contains(".db")) {
                let _ = tokio::fs::remove_file(e.path()).await;
            }
        }
    }

    /// Ersetzt die Datenbank durch eine geprüfte Sicherung. Vorher entsteht eine Sicherung des jetzigen Stands.
    /// Zugangsdaten einer Sicherung mit Passwort werden auf den eigenen Schlüssel umgestellt.
    /// `first`: nur solange es kein Konto gibt.
    pub async fn restore(&self, from: &Path, unlock: Option<(&Vault, &str)>, first: bool) -> Result<()> {
        check(from).await?;
        let _w = self.writer.lock().await;
        if first && self.has_user().await? {
            return Err(Error::Conflict("Nodus.nx ist bereits eingerichtet.".into()));
        }
        let db = self.db_path();
        let next = self.dir.join("restore.db");
        let clear = async |n: &str| {
            for s in ["", "-wal", "-shm"] {
                let _ = tokio::fs::remove_file(self.dir.join(format!("{n}{s}"))).await;
            }
        };
        clear("restore.db").await;
        tokio::fs::copy(from, &next).await?;
        // Migrieren, bevor etwas ersetzt wird: schlägt das fehl, bleibt alles wie es war.
        let trial = match connect(&next).await {
            Ok(t) => t,
            Err(e) => {
                clear("restore.db").await;
                return Err(e);
            }
        };
        let ready = async {
            same_schema(&trial, &self.dir.join("restore.schema.db")).await?;
            sqlx::query("DELETE FROM session").execute(&trial).await?;
            unseal(&trial, unlock).await?;
            sqlx::query("PRAGMA wal_checkpoint(TRUNCATE)").execute(&trial).await?;
            Ok(())
        }
        .await;
        trial.close().await;
        clear("restore.schema.db").await;
        if let Err(e) = ready {
            clear("restore.db").await;
            return Err(e);
        }
        snapshot_file(&db, &self.dir, "restore", None).await?;

        let mut pool = self.pool.write().await;
        pool.close().await;
        for s in ["-wal", "-shm"] {
            let _ = tokio::fs::remove_file(self.dir.join(format!("nodus.db{s}"))).await;
            let _ = tokio::fs::remove_file(self.dir.join(format!("restore.db{s}"))).await;
        }
        let swapped = tokio::fs::rename(&next, &db).await;
        *pool = connect(&db).await?;
        drop(pool);
        swapped?;
        self.touched();
        Ok(())
    }

    /// Größe der Datenbankdatei in Byte.
    pub async fn size(&self) -> u64 {
        tokio::fs::metadata(self.db_path()).await.map_or(0, |m| m.len())
    }

    /// Nur für Tests: freies SQL.
    #[doc(hidden)]
    pub async fn exec(&self, sql: &str) -> Result<()> {
        sqlx::raw_sql(AssertSqlSafe(sql.to_string())).execute(&self.pool().await).await?;
        self.touched();
        Ok(())
    }
}
