//! Seiten in Markdown. Gespeichert wird nur der Text, dargestellt wird im Browser.
use crate::{
    history::{note_from, Note},
    misc::clean_name,
    now, Error, Result, Store,
};
use serde::{Deserialize, Serialize};
use sqlx::Row;

const MAX: usize = 200_000;

#[derive(Serialize, Clone, Debug)]
pub struct Page {
    pub id: i64,
    pub title: String,
    pub body: String,
    pub created_at: i64,
    pub updated_at: i64,
}

impl Page {
    /// Einträge, auf die die Seite verweist.
    pub fn entities(&self) -> Vec<i64> {
        linked(&self.body)
    }
}

/// Einträge, auf die ein Seitentext verweist.
pub(crate) fn linked(body: &str) -> Vec<i64> {
    let mut out = vec![];
    for part in body.split("#/geraet/").skip(1) {
        let n: String = part.chars().take_while(char::is_ascii_digit).collect();
        if let Ok(id) = n.parse() && !out.contains(&id) {
            out.push(id);
        }
    }
    out
}

#[derive(Deserialize)]
pub struct PageInput {
    pub title: String,
    #[serde(default)]
    pub body: String,
    /// Stand, auf dem die Änderung beruht.
    #[serde(default)]
    pub updated_at: i64,
}

fn check(x: &PageInput) -> Result<String> {
    if x.body.len() > MAX {
        return Err(Error::invalid("body", "Die Seite ist zu lang, höchstens 200.000 Zeichen."));
    }
    clean_name(&x.title, "title", 120)
}

fn same_title(e: sqlx::Error) -> Error {
    match &e {
        sqlx::Error::Database(d) if d.is_unique_violation() => Error::invalid("title", "Diesen Titel gibt es schon."),
        _ => e.into(),
    }
}

impl Store {
    pub async fn pages(&self) -> Result<Vec<Page>> {
        let rows = sqlx::query("SELECT id, title, body, created_at, updated_at FROM page ORDER BY title").fetch_all(&self.pool().await).await?;
        Ok(rows.iter().map(|r| Page { id: r.get(0), title: r.get(1), body: r.get(2), created_at: r.get(3), updated_at: r.get(4) }).collect())
    }

    pub async fn add_page(&self, x: PageInput) -> Result<Page> {
        let title = check(&x)?;
        let _w = self.writer.lock().await;
        let mut tx = self.pool().await.begin().await?;
        let at = now();
        let id = sqlx::query_scalar("INSERT INTO page (title, body, created_at, updated_at) VALUES (?, ?, ?, ?) RETURNING id").bind(&title).bind(&x.body).bind(at).bind(at).fetch_one(&mut *tx).await.map_err(same_title)?;
        note_from(&mut tx, "manual", Note { entity: None, subject: &title, kind: "page", field: None, old: None, new: Some("angelegt"), op: None }).await?;
        tx.commit().await?;
        self.touched();
        Ok(Page { id, title, body: x.body, created_at: at, updated_at: at })
    }

    /// `None`, wenn die Seite inzwischen woanders geändert wurde.
    pub async fn save_page(&self, id: i64, x: PageInput) -> Result<Option<Page>> {
        let title = check(&x)?;
        let _w = self.writer.lock().await;
        let mut tx = self.pool().await.begin().await?;
        let old = sqlx::query("SELECT created_at, updated_at FROM page WHERE id = ?").bind(id).fetch_optional(&mut *tx).await?.ok_or(Error::NotFound)?;
        let before: i64 = old.get(1);
        if before != x.updated_at {
            return Ok(None);
        }
        let at = now().max(before + 1);
        sqlx::query("UPDATE page SET title = ?, body = ?, updated_at = ? WHERE id = ?").bind(&title).bind(&x.body).bind(at).bind(id).execute(&mut *tx).await.map_err(same_title)?;
        note_from(&mut tx, "manual", Note { entity: None, subject: &title, kind: "page", field: None, old: Some("vorher"), new: Some("geändert"), op: None }).await?;
        tx.commit().await?;
        self.touched();
        Ok(Some(Page { id, title, body: x.body, created_at: old.get(0), updated_at: at }))
    }

    pub async fn delete_page(&self, id: i64) -> Result<()> {
        let _w = self.writer.lock().await;
        let mut tx = self.pool().await.begin().await?;
        let title: String = sqlx::query_scalar("DELETE FROM page WHERE id = ? RETURNING title").bind(id).fetch_optional(&mut *tx).await?.ok_or(Error::NotFound)?;
        note_from(&mut tx, "manual", Note { entity: None, subject: &title, kind: "page", field: None, old: Some("entfernt"), new: None, op: None }).await?;
        tx.commit().await?;
        self.touched();
        Ok(())
    }
}
