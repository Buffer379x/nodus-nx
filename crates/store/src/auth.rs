use crate::{now, Error, Result, Store};
use serde::Serialize;
use sqlx::Row;

pub struct Session {
    pub user_id: i64,
    pub user: String,
    pub csrf: String,
}

#[derive(Serialize)]
pub struct SessionInfo {
    pub id: String,
    pub created_at: i64,
    pub last_used: i64,
    pub ip: Option<String>,
    pub agent: Option<String>,
    pub current: bool,
}

const SESSION_MS: i64 = 30 * 86_400_000;

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

impl Store {
    pub async fn has_user(&self) -> Result<bool> {
        Ok(sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM user").fetch_one(&self.pool().await).await? > 0)
    }

    /// Legt das einzige Konto an. Existiert schon eines, schlägt das fehl.
    pub async fn create_user(&self, name: &str, password_hash: &str) -> Result<i64> {
        let _w = self.writer.lock().await;
        let id = sqlx::query_scalar("INSERT INTO user (name, password, created_at) SELECT ?, ?, ? WHERE NOT EXISTS (SELECT 1 FROM user) RETURNING id")
            .bind(name)
            .bind(password_hash)
            .bind(now())
            .fetch_optional(&self.pool().await)
            .await?;
        id.ok_or_else(|| Error::Conflict("Es gibt bereits ein Konto.".into()))
    }

    /// Von dieser Adresse gibt es eine Sitzung des Kontos.
    pub async fn knows_address(&self, user: i64, ip: &str) -> Result<bool> {
        Ok(sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM session WHERE user_id = ? AND ip = ?").bind(user).bind(ip).fetch_one(&self.pool().await).await? > 0)
    }

    pub async fn password_of(&self, name: &str) -> Result<Option<(i64, String)>> {
        Ok(sqlx::query("SELECT id, password FROM user WHERE name = ?").bind(name).fetch_optional(&self.pool().await).await?.map(|r| (r.get(0), r.get(1))))
    }

    /// Setzt das Passwort und beendet alle anderen Sitzungen.
    pub async fn set_password(&self, user: i64, hash: &str, keep: &[u8]) -> Result<()> {
        let _w = self.writer.lock().await;
        let pool = self.pool().await;
        sqlx::query("UPDATE user SET password = ? WHERE id = ?").bind(hash).bind(user).execute(&pool).await?;
        sqlx::query("DELETE FROM session WHERE user_id = ? AND token_hash <> ?").bind(user).bind(keep).execute(&pool).await?;
        Ok(())
    }

    pub async fn create_session(&self, token_hash: &[u8], user: i64, csrf: &str, ip: &str, agent: &str) -> Result<()> {
        let _w = self.writer.lock().await;
        let t = now();
        sqlx::query("INSERT INTO session (token_hash, user_id, csrf, created_at, last_used, expires_at, ip, agent) VALUES (?,?,?,?,?,?,?,?)")
            .bind(token_hash)
            .bind(user)
            .bind(csrf)
            .bind(t)
            .bind(t)
            .bind(t + SESSION_MS)
            .bind(ip)
            .bind(agent)
            .execute(&self.pool().await)
            .await?;
        Ok(())
    }

    pub async fn session(&self, token_hash: &[u8]) -> Result<Option<Session>> {
        let t = now();
        let pool = self.pool().await;
        let Some(r) = sqlx::query("SELECT s.user_id, u.name, s.csrf, s.last_used FROM session s JOIN user u ON u.id = s.user_id WHERE s.token_hash = ? AND s.expires_at > ?")
            .bind(token_hash)
            .bind(t)
            .fetch_optional(&pool)
            .await?
        else {
            return Ok(None);
        };
        // Zeitstempel höchstens alle 15 Minuten schreiben.
        if t - r.get::<i64, _>(3) > 900_000 {
            let _w = self.writer.lock().await;
            sqlx::query("UPDATE session SET last_used = ?, expires_at = ? WHERE token_hash = ?").bind(t).bind(t + SESSION_MS).bind(token_hash).execute(&pool).await?;
        }
        Ok(Some(Session { user_id: r.get(0), user: r.get(1), csrf: r.get(2) }))
    }

    pub async fn sessions(&self, user: i64, current: &[u8]) -> Result<Vec<SessionInfo>> {
        let rows = sqlx::query("SELECT token_hash, created_at, last_used, ip, agent FROM session WHERE user_id = ? AND expires_at > ? ORDER BY last_used DESC")
            .bind(user)
            .bind(now())
            .fetch_all(&self.pool().await)
            .await?;
        Ok(rows
            .iter()
            .map(|r| {
                let h: &[u8] = r.get(0);
                SessionInfo { id: hex(&h[..h.len().min(8)]), created_at: r.get(1), last_used: r.get(2), ip: r.get(3), agent: r.get(4), current: h == current }
            })
            .collect())
    }

    pub async fn end_session(&self, token_hash: &[u8]) -> Result<()> {
        let _w = self.writer.lock().await;
        sqlx::query("DELETE FROM session WHERE token_hash = ?").bind(token_hash).execute(&self.pool().await).await?;
        Ok(())
    }

    /// Beendet eine Sitzung anhand der gekürzten Kennung, `None` beendet alle anderen.
    pub async fn revoke(&self, user: i64, id: Option<&str>, current: &[u8]) -> Result<u64> {
        let _w = self.writer.lock().await;
        let pool = self.pool().await;
        let r = match id {
            Some(id) => sqlx::query("DELETE FROM session WHERE user_id = ? AND lower(hex(substr(token_hash,1,8))) = ?").bind(user).bind(id).execute(&pool).await?,
            None => sqlx::query("DELETE FROM session WHERE user_id = ? AND token_hash <> ?").bind(user).bind(current).execute(&pool).await?,
        };
        Ok(r.rows_affected())
    }
}
