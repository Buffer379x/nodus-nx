mod admin;
mod entities;
mod export;
mod integrations;
mod jobs;
mod links;
mod modules;
mod networks;
mod overview;
mod session;

pub use entities::uplink;

use crate::{assets, auth, Shared};
use axum::{
    extract::DefaultBodyLimit,
    http::{header, HeaderName, HeaderValue},
    middleware::{self, Next},
    response::Response,
    routing::{delete, get, post, put},
    Router,
};
use tower_http::compression::{predicate::{NotForContentType, Predicate, SizeAbove}, CompressionLayer};

const CSP: &str = "default-src 'none'; script-src 'self'; style-src 'self'; font-src 'self'; img-src 'self' data:; connect-src 'self'; manifest-src 'self'; form-action 'self'; base-uri 'none'; frame-ancestors 'none'";

pub fn router(app: Shared) -> Router {
    let api = Router::new()
        .route("/health", get(session::health))
        .route("/boot", get(session::boot))
        .route("/setup", post(session::setup))
        .route("/setup/restore", post(session::setup_restore).layer(DefaultBodyLimit::disable()))
        .route("/login", post(session::login))
        .route("/logout", post(session::logout))
        .route("/password", post(session::password))
        .route("/sessions", get(session::list).delete(session::revoke_others))
        .route("/sessions/{id}", delete(session::revoke))
        .route("/events", get(overview::events))
        .route("/meta", get(overview::meta))
        .route("/tree", get(overview::tree))
        .route("/tree/{kind}/{id}", get(overview::branch))
        .route("/report", get(overview::report))
        .route("/search", get(overview::search))
        .route("/changes", get(overview::changes))
        .route("/review", get(overview::review))
        .route("/entities", get(entities::list).post(entities::create))
        .route("/entities/suggest", get(entities::suggest))
        .route("/entities/bulk", post(entities::bulk))
        .route("/entities/{id}", get(entities::detail).patch(entities::update).delete(entities::remove))
        .route("/entities/{id}/merge", get(links::preview).post(links::merge))
        .route("/entities/{id}/group/{kind}", get(entities::group))
        .route("/records/{id}/split", post(links::split))
        .route("/cases/{id}", post(links::decide))
        .route("/integrations", get(integrations::list).post(integrations::create))
        .route("/integrations/{id}", put(integrations::update).delete(integrations::remove))
        .route("/integrations/{id}/check", post(integrations::check))
        .route("/integrations/{id}/pin", put(integrations::pin))
        .route("/integrations/{id}/sync", post(integrations::run))
        .route("/integrations/{id}/disks", post(integrations::read_disks))
        .route("/integrations/{id}/runs", get(integrations::runs))
        .route("/jobs", get(jobs::list).post(jobs::create))
        .route("/jobs/{id}", put(jobs::update).delete(jobs::remove))
        .route("/smart-tests", get(modules::smart_tests).post(modules::add_smart_test))
        .route("/smart-tests/{id}", put(modules::save_smart_test).patch(modules::archive_smart_test).delete(modules::remove_smart_test))
        .route("/pages", get(modules::pages).post(modules::add_page))
        .route("/pages/{id}", get(modules::page).put(modules::save_page).delete(modules::remove_page))
        .route("/group/{kind}", get(entities::group_all))
        .route("/export", get(export::export))
        .route("/operations/{id}/undo", post(entities::undo))
        .route("/networks", post(networks::create))
        .route("/networks/assigned", get(networks::assigned))
        .route("/networks/{id}", get(networks::detail).put(networks::update).delete(networks::remove))
        .route("/networks/{id}/ranges", post(networks::add_range))
        .route("/networks/{id}/ranges/{range}", put(networks::update_range).delete(networks::remove_range))
        .route("/settings/{key}", put(admin::set_setting))
        .route("/modules/{id}", put(admin::set_module))
        .route("/views", post(admin::add_view))
        .route("/views/order", put(admin::order_views))
        .route("/views/{id}", put(admin::update_view).delete(admin::remove_view))
        .route("/labels/{kind}", post(admin::add_label))
        .route("/labels/{kind}/{id}", put(admin::rename_label).delete(admin::remove_label))
        .route("/fields", post(admin::add_field))
        .route("/fields/{id}", put(admin::update_field).delete(admin::remove_field))
        .route("/backups", get(admin::backups).post(admin::backup))
        .route("/backups/upload", post(admin::restore_upload).layer(DefaultBodyLimit::disable()))
        .route("/backups/{name}", get(admin::download).delete(admin::remove_backup))
        .route("/backups/{name}/restore", post(admin::restore))
        .fallback(|| async { crate::error::ApiError::not_found() })
        .layer(DefaultBodyLimit::max(512 * 1024))
        .layer(middleware::from_fn_with_state(app.clone(), auth::guard))
        .with_state(app);
    let zip = CompressionLayer::new().compress_when(SizeAbove::new(1024).and(NotForContentType::new("text/event-stream")).and(NotForContentType::new("font/woff2")).and(NotForContentType::new("application/octet-stream")));
    Router::new().nest("/api/v1", api).fallback(assets::serve).layer(zip).layer(middleware::from_fn(headers))
}

async fn headers(req: axum::extract::Request, next: Next) -> Response {
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    for (k, v) in [
        (header::CONTENT_SECURITY_POLICY, CSP),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        (header::REFERRER_POLICY, "no-referrer"),
        (HeaderName::from_static("cross-origin-opener-policy"), "same-origin"),
        (HeaderName::from_static("cross-origin-resource-policy"), "same-origin"),
        (HeaderName::from_static("permissions-policy"), "camera=(), microphone=(), geolocation=()"),
    ] {
        h.insert(k, HeaderValue::from_static(v));
    }
    res
}
