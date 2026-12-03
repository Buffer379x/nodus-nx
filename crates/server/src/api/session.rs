use crate::{
    auth::{self, Me, Peer},
    error::{ApiError, ApiResult},
    Shared,
};
use axum::{
    body::Body,
    extract::{Path, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Extension, Json,
};
use serde::Deserialize;
use serde_json::{json, Value};

pub async fn health(State(app): State<Shared>) -> ApiResult<&'static str> {
    app.store.ping().await?;
    Ok("ok")
}

/// Was die Oberfläche vor der Anmeldung wissen muss. Das Erscheinungsbild gilt auch für die Anmeldung.
pub async fn boot(State(app): State<Shared>, Extension(peer): Extension<Peer>, headers: HeaderMap, me: Option<Extension<Me>>) -> ApiResult<Json<Value>> {
    let s = app.store.settings().await?;
    let setup = !app.store.has_user().await?;
    let blocked = if setup { auth::setup_allowed(&app, &peer, &headers).await.err().map(|e| e.message) } else { None };
    Ok(Json(json!({
        "setup": setup,
        "setup_blocked": blocked,
        "user": me.as_ref().map(|m| &m.name),
        "token": me.as_ref().map(|m| &m.csrf),
        "version": env!("CARGO_PKG_VERSION"),
        "https": peer.https,
        "appearance": s.get("appearance"),
        "min_password": auth::MIN_PASSWORD,
    })))
}

#[derive(Deserialize)]
pub struct Login {
    user: String,
    password: String,
}

async fn start(app: &Shared, peer: &Peer, headers: &HeaderMap, user: i64, name: &str) -> ApiResult<Response> {
    let token = auth::hex(&auth::random::<32>()?);
    let csrf = auth::hex(&auth::random::<16>()?);
    let agent: String = headers.get(header::USER_AGENT).and_then(|v| v.to_str().ok()).unwrap_or("").chars().take(200).collect();
    app.store.create_session(&auth::token_hash(&token), user, &csrf, &peer.ip.to_string(), &agent).await?;
    Ok(([(header::SET_COOKIE, auth::cookie(&token, peer))], Json(json!({"user": name, "token": csrf}))).into_response())
}

pub async fn setup(State(app): State<Shared>, Extension(peer): Extension<Peer>, headers: HeaderMap, Json(b): Json<Login>) -> ApiResult<Response> {
    auth::setup_allowed(&app, &peer, &headers).await?;
    let name = b.user.trim();
    if name.is_empty() || name.chars().count() > 60 {
        return Err(ApiError::invalid("user", "Bitte einen Namen mit höchstens 60 Zeichen eingeben."));
    }
    let hash = auth::hash_password(&app, b.password).await?;
    let id = app.store.create_user(name, &hash).await?;
    tracing::info!("Konto eingerichtet");
    start(&app, &peer, &headers, id, name).await
}

pub async fn setup_restore(State(app): State<Shared>, Extension(peer): Extension<Peer>, headers: HeaderMap, body: Body) -> ApiResult<StatusCode> {
    auth::setup_allowed(&app, &peer, &headers).await?;
    let Ok(_one) = app.setup_upload.try_acquire() else {
        return Err(ApiError::new(StatusCode::CONFLICT, "running", "Es wird gerade eine Sicherung übertragen."));
    };
    super::admin::restore_body(&app, &headers, body, true).await
}

pub async fn login(State(app): State<Shared>, Extension(peer): Extension<Peer>, headers: HeaderMap, Json(b): Json<Login>) -> ApiResult<Response> {
    let (user, wrong) = (b.user.trim(), || ApiError::new(StatusCode::UNAUTHORIZED, "credentials", "Name oder Passwort stimmt nicht."));
    let long = user.chars().count() > 60;
    let found = if long { None } else { app.store.password_of(user).await? };
    let (id, stored) = found.map_or((0, None), |(i, p)| (i, Some(p)));
    let familiar = app.store.knows_address(id, &peer.ip.to_string()).await?;
    let keys = auth::limit_keys(&peer, if long { "" } else { user }, familiar);
    app.limiter.take(&keys)?;
    if !auth::verify(&app, stored, b.password).await? {
        tracing::warn!(ip = %peer.ip, "Anmeldung abgelehnt");
        return Err(wrong());
    }
    app.limiter.clear(&keys);
    start(&app, &peer, &headers, id, user).await
}

pub async fn logout(State(app): State<Shared>, Extension(peer): Extension<Peer>, Extension(me): Extension<Me>) -> ApiResult<Response> {
    app.store.end_session(&me.token).await?;
    Ok((StatusCode::NO_CONTENT, [(header::SET_COOKIE, auth::cookie("", &peer))]).into_response())
}

#[derive(Deserialize)]
pub struct NewPassword {
    current: String,
    password: String,
}

pub async fn password(State(app): State<Shared>, Extension(peer): Extension<Peer>, Extension(me): Extension<Me>, Json(b): Json<NewPassword>) -> ApiResult<StatusCode> {
    let keys = auth::limit_keys(&peer, &me.name, true);
    app.limiter.take(&keys)?;
    let stored = app.store.password_of(&me.name).await?.map(|x| x.1);
    if !auth::verify(&app, stored, b.current).await? {
        return Err(ApiError::invalid("current", "Das jetzige Passwort stimmt nicht."));
    }
    app.limiter.clear(&keys);
    let hash = auth::hash_password(&app, b.password).await?;
    app.store.set_password(me.id, &hash, &me.token).await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn list(State(app): State<Shared>, Extension(me): Extension<Me>) -> ApiResult<impl IntoResponse> {
    Ok(Json(app.store.sessions(me.id, &me.token).await?))
}

pub async fn revoke(State(app): State<Shared>, Extension(me): Extension<Me>, Path(id): Path<String>) -> ApiResult<StatusCode> {
    match app.store.revoke(me.id, Some(&id), &me.token).await? {
        0 => Err(ApiError::not_found()),
        _ => Ok(StatusCode::NO_CONTENT),
    }
}

pub async fn revoke_others(State(app): State<Shared>, Extension(me): Extension<Me>) -> ApiResult<StatusCode> {
    app.store.revoke(me.id, None, &me.token).await?;
    Ok(StatusCode::NO_CONTENT)
}
