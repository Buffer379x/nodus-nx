use crate::Shared;
use std::time::Duration;

/// Tägliche Pflege: Sicherung und Aufbewahrung. Prüft stündlich, damit ein Neustart nichts verschluckt.
pub async fn run(app: Shared) {
    let mut tick = tokio::time::interval(Duration::from_secs(3600));
    loop {
        tick.tick().await;
        if let Err(e) = daily(&app).await {
            tracing::warn!(error = %e, "Tägliche Pflege unvollständig");
        }
    }
}

pub async fn daily(app: &Shared) -> nodus_store::Result<()> {
    let s = app.store.settings().await?;
    let num = |key: &str, d: i64| s.get("backup").and_then(|v| v[key].as_i64()).unwrap_or(d);
    app.store.prune(num("history_days", 365)).await?;
    app.store.tidy().await?;
    let on = s.get("backup").and_then(|v| v["daily"].as_bool()).unwrap_or(true);
    if !on || !app.store.has_user().await? {
        return Ok(());
    }
    let last = app.store.backups().await?.into_iter().filter(|b| b.kind == "daily").map(|b| b.at).max().unwrap_or(0);
    if nodus_store::now() - last > 24 * 3_600_000 - 60_000 {
        let name = app.store.backup("daily").await?;
        tracing::info!(file = %name, "Tägliche Sicherung erstellt");
        app.store.trim_backups(num("keep", 14).max(1) as usize).await?;
    }
    Ok(())
}
