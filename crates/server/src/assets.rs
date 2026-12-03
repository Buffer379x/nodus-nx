//! Eingebettete Oberfläche.
use axum::{
    http::{header, HeaderMap, StatusCode, Uri},
    response::{IntoResponse, Response},
};

#[derive(rust_embed::RustEmbed)]
#[folder = "../../web/dist"]
struct Dist;

pub async fn serve(uri: Uri, headers: HeaderMap) -> Response {
    let path = uri.path().trim_start_matches('/');
    let path = if path.is_empty() { "index.html" } else { path };
    let Some(f) = Dist::get(path) else {
        return (StatusCode::NOT_FOUND, "Nicht gefunden").into_response();
    };
    let tag = format!("\"{}\"", f.metadata.sha256_hash()[..8].iter().map(|b| format!("{b:02x}")).collect::<String>());
    // Dateien unter assets/ tragen ihren Hash im Namen.
    let cache = if path.starts_with("assets/") { "public, max-age=31536000, immutable" } else { "no-cache" };
    let common = [(header::CACHE_CONTROL, cache.to_string()), (header::ETAG, tag.clone())];
    if headers.get(header::IF_NONE_MATCH).is_some_and(|v| v.as_bytes() == tag.as_bytes()) {
        return (StatusCode::NOT_MODIFIED, common).into_response();
    }
    let mime = match path.rsplit('.').next() {
        Some("html") => "text/html; charset=utf-8",
        Some("js") => "text/javascript; charset=utf-8",
        Some("css") => "text/css; charset=utf-8",
        Some("webmanifest") => "application/manifest+json",
        _ => f.metadata.mimetype(),
    };
    (common, [(header::CONTENT_TYPE, mime.to_string())], f.data.into_owned()).into_response()
}
