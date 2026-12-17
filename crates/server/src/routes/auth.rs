use axum::extract::State;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};
use axum::{Form, Json};
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use chrono::{DateTime, Duration, Utc};
use recetario_core::{AuthResponse, LoginRequest, RefreshRequest, RegisterRequest, UserPublic};
use serde::Deserialize;
use sqlx::Row;
use uuid::Uuid;

use crate::auth::{
    ACCESS_TOKEN_TTL_SECONDS, AUTH_COOKIE_NAME, REFRESH_TOKEN_TTL_DAYS, generate_access_token,
    hash_password, hash_refresh_token, verify_password,
};
use crate::error::AppError;
use crate::AppState;

pub const DEFAULT_AUTH_REDIRECT: &str = "/recipes";

pub fn sanitize_next_path(raw: Option<&str>) -> String {
    match raw.map(str::trim) {
        Some(path) if path.starts_with('/') && !path.starts_with("//") => path.to_string(),
        _ => DEFAULT_AUTH_REDIRECT.to_string(),
    }
}

pub fn encode_query_component(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for byte in raw.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => {
                out.push_str(&format!("%{byte:02X}"));
            }
        }
    }
    out
}

fn build_auth_cookie(token: String) -> Cookie<'static> {
    Cookie::build((AUTH_COOKIE_NAME, token))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .max_age(time::Duration::seconds(ACCESS_TOKEN_TTL_SECONDS))
        .build()
}

fn clear_auth_cookie(jar: CookieJar) -> CookieJar {
    jar.remove(
        Cookie::build((AUTH_COOKIE_NAME, ""))
            .path("/")
            .http_only(true)
            .same_site(SameSite::Lax)
            .build(),
    )
}

fn format_app_error_for_ui(err: &AppError) -> String {
    match err {
        AppError::Validation(details) if !details.is_empty() => details.join(" · "),
        AppError::BadRequest(msg)
        | AppError::Unauthorized(msg)
        | AppError::Forbidden(msg)
        | AppError::NotFound(msg)
        | AppError::Conflict(msg) => msg.clone(),
        _ => "No se pudo completar la solicitud. Inténtalo de nuevo.".to_string(),
    }
}

async fn issue_session(
    state: &AppState,
    user: UserPublic,
) -> Result<(AuthResponse, CookieJar), AppError> {
    let access_token =
        generate_access_token(&user.id, &user.email, user.is_admin, &state.jwt_secret)?;
    let raw_refresh = Uuid::new_v4().to_string();
    let token_hash = hash_refresh_token(&raw_refresh);
    let now = Utc::now();
    let expires_at = now + Duration::days(REFRESH_TOKEN_TTL_DAYS);

    sqlx::query(
        "INSERT INTO refresh_tokens (id, user_id, token_hash, expires_at, created_at) VALUES (?, ?, ?, ?, ?)",
    )
    .bind(Uuid::new_v4().to_string())
    .bind(&user.id)
    .bind(&token_hash)
    .bind(expires_at.to_rfc3339())
    .bind(now.to_rfc3339())
    .execute(&state.pool)
    .await?;

    let jar = CookieJar::new().add(build_auth_cookie(access_token.clone()));
    let resp = AuthResponse {
        access_token,
        refresh_token: raw_refresh,
        expires_in: ACCESS_TOKEN_TTL_SECONDS,
        user,
    };
    Ok((resp, jar))
}

async fn register_user(
    state: &AppState,
    mut req: RegisterRequest,
) -> Result<(AuthResponse, CookieJar), AppError> {
    req.email = req.email.trim().to_ascii_lowercase();
    req.username = req.username.trim().to_ascii_lowercase();

    if let Err(errs) = req.validate() {
        return Err(AppError::Validation(errs));
    }

    let exists: Option<i64> =
        sqlx::query_scalar("SELECT 1 FROM users WHERE email = ? OR username = ? LIMIT 1")
            .bind(&req.email)
            .bind(&req.username)
            .fetch_optional(&state.pool)
            .await?;

    if exists.is_some() {
        return Err(AppError::Conflict(
            "El correo electrónico o el nombre de usuario ya están registrados".to_string(),
        ));
    }

    let user_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM users")
        .fetch_one(&state.pool)
        .await?;
    let is_admin = user_count == 0;

    let id = Uuid::new_v4().to_string();
    let password_hash = hash_password(&req.password)?;
    let now = Utc::now();

    sqlx::query(
        "INSERT INTO users (id, email, username, first_name, last_name, password_hash, is_admin, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&req.email)
    .bind(&req.username)
    .bind(req.first_name.trim())
    .bind(req.last_name.trim())
    .bind(&password_hash)
    .bind(if is_admin { 1_i64 } else { 0_i64 })
    .bind(now.to_rfc3339())
    .bind(now.to_rfc3339())
    .execute(&state.pool)
    .await
    .map_err(|e| {
        let msg = e.to_string().to_ascii_lowercase();
        if msg.contains("unique constraint") {
            AppError::Conflict(
                "El correo electrónico o el nombre de usuario ya están registrados".to_string(),
            )
        } else {
            AppError::Database(e)
        }
    })?;

    let user = UserPublic {
        id,
        email: req.email,
        username: req.username,
        first_name: req.first_name.trim().to_string(),
        last_name: req.last_name.trim().to_string(),
        avatar_url: None,
        is_admin,
        created_at: now,
    };

    issue_session(state, user).await
}

async fn authenticate_user(
    state: &AppState,
    mut req: LoginRequest,
) -> Result<(AuthResponse, CookieJar), AppError> {
    req.email = req.email.trim().to_ascii_lowercase();
    if let Err(errs) = req.validate() {
        return Err(AppError::Validation(errs));
    }

    let row = sqlx::query(
        "SELECT id, email, username, first_name, last_name, password_hash, avatar_url, is_admin, created_at
         FROM users WHERE email = ? OR username = ?",
    )
    .bind(&req.email)
    .bind(&req.email)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::Unauthorized("Credenciales inválidas".to_string()))?;

    let password_hash: String = row.try_get("password_hash")?;
    if !verify_password(&req.password, &password_hash) {
        return Err(AppError::Unauthorized(
            "Credenciales inválidas".to_string(),
        ));
    }

    let is_admin: i64 = row.try_get("is_admin")?;
    let created_at_str: String = row.try_get("created_at")?;
    let created_at = DateTime::parse_from_rfc3339(&created_at_str)
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now());

    let user = UserPublic {
        id: row.try_get("id")?,
        email: row.try_get("email")?,
        username: row.try_get("username")?,
        first_name: row.try_get("first_name")?,
        last_name: row.try_get("last_name")?,
        avatar_url: row.try_get("avatar_url")?,
        is_admin: is_admin != 0,
        created_at,
    };

    issue_session(state, user).await
}

pub async fn register(
    State(state): State<AppState>,
    Json(req): Json<RegisterRequest>,
) -> Result<(StatusCode, CookieJar, Json<AuthResponse>), AppError> {
    let (resp, jar) = register_user(&state, req).await?;
    Ok((StatusCode::CREATED, jar, Json(resp)))
}

pub async fn login(
    State(state): State<AppState>,
    Json(req): Json<LoginRequest>,
) -> Result<(StatusCode, CookieJar, Json<AuthResponse>), AppError> {
    let (resp, jar) = authenticate_user(&state, req).await?;
    Ok((StatusCode::OK, jar, Json(resp)))
}

pub async fn refresh(
    State(state): State<AppState>,
    Json(req): Json<RefreshRequest>,
) -> Result<(StatusCode, CookieJar, Json<AuthResponse>), AppError> {
    let token_hash = hash_refresh_token(req.refresh_token.trim());
    let now = Utc::now();

    let row = sqlx::query(
        "SELECT rt.id AS rt_id, rt.expires_at, rt.revoked_at,
                u.id, u.email, u.username, u.first_name, u.last_name, u.avatar_url, u.is_admin, u.created_at
         FROM refresh_tokens rt
         JOIN users u ON u.id = rt.user_id
         WHERE rt.token_hash = ?",
    )
    .bind(&token_hash)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::Unauthorized("Invalid refresh token".to_string()))?;

    let revoked_at: Option<String> = row.try_get("revoked_at")?;
    if revoked_at.is_some() {
        return Err(AppError::Unauthorized(
            "Refresh token has been revoked".to_string(),
        ));
    }

    let expires_at_str: String = row.try_get("expires_at")?;
    let expires_at = DateTime::parse_from_rfc3339(&expires_at_str)
        .map(|dt| dt.with_timezone(&Utc))
        .map_err(|_| AppError::Unauthorized("Invalid refresh token".to_string()))?;

    if expires_at <= now {
        return Err(AppError::Unauthorized(
            "Refresh token has expired".to_string(),
        ));
    }

    let rt_id: String = row.try_get("rt_id")?;
    sqlx::query("UPDATE refresh_tokens SET revoked_at = ? WHERE id = ?")
        .bind(now.to_rfc3339())
        .bind(&rt_id)
        .execute(&state.pool)
        .await?;

    let is_admin: i64 = row.try_get("is_admin")?;
    let created_at_str: String = row.try_get("created_at")?;
    let created_at = DateTime::parse_from_rfc3339(&created_at_str)
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now());

    let user = UserPublic {
        id: row.try_get("id")?,
        email: row.try_get("email")?,
        username: row.try_get("username")?,
        first_name: row.try_get("first_name")?,
        last_name: row.try_get("last_name")?,
        avatar_url: row.try_get("avatar_url")?,
        is_admin: is_admin != 0,
        created_at,
    };

    let (resp, jar) = issue_session(&state, user).await?;
    Ok((StatusCode::OK, jar, Json(resp)))
}

pub async fn logout(
    State(state): State<AppState>,
    jar: CookieJar,
    body: Option<Json<RefreshRequest>>,
) -> Result<(StatusCode, CookieJar), AppError> {
    if let Some(Json(req)) = body {
        let token_hash = hash_refresh_token(req.refresh_token.trim());
        sqlx::query("UPDATE refresh_tokens SET revoked_at = ? WHERE token_hash = ?")
            .bind(Utc::now().to_rfc3339())
            .bind(&token_hash)
            .execute(&state.pool)
            .await?;
    }

    let cleared = clear_auth_cookie(jar);
    Ok((StatusCode::NO_CONTENT, cleared))
}

#[derive(Debug, Deserialize)]
pub struct LoginFormPayload {
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub next: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RegisterFormPayload {
    #[serde(default)]
    pub email: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub next: Option<String>,
}

fn build_auth_error_redirect(
    base_path: &str,
    error: &str,
    email: &str,
    username: Option<&str>,
    next: Option<&str>,
) -> String {
    let mut params = vec![format!("error={}", encode_query_component(error))];
    let trimmed_email = email.trim();
    if !trimmed_email.is_empty() {
        params.push(format!("email={}", encode_query_component(trimmed_email)));
    }
    if let Some(trimmed_username) = username.map(str::trim).filter(|u| !u.is_empty()) {
        params.push(format!(
            "username={}",
            encode_query_component(trimmed_username)
        ));
    }
    if let Some(valid_next) = next
        .map(str::trim)
        .filter(|n| n.starts_with('/') && !n.starts_with("//"))
    {
        params.push(format!("next={}", encode_query_component(valid_next)));
    }
    format!("{base_path}?{}", params.join("&"))
}

pub async fn login_form(
    State(state): State<AppState>,
    Form(form): Form<LoginFormPayload>,
) -> Response {
    let next = form.next.clone();
    let email = form.email.clone();
    let req = LoginRequest {
        email: form.email,
        password: form.password,
    };

    match authenticate_user(&state, req).await {
        Ok((_, jar)) => {
            let dest = sanitize_next_path(next.as_deref());
            (jar, Redirect::to(&dest)).into_response()
        }
        Err(err) => {
            let msg = format_app_error_for_ui(&err);
            let location = build_auth_error_redirect("/login", &msg, &email, None, next.as_deref());
            Redirect::to(&location).into_response()
        }
    }
}

pub async fn register_form(
    State(state): State<AppState>,
    Form(form): Form<RegisterFormPayload>,
) -> Response {
    let next = form.next.clone();
    let email = form.email.clone();
    let username = form.username.clone();
    let req = RegisterRequest {
        email: form.email,
        username: form.username,
        password: form.password,
        first_name: String::new(),
        last_name: String::new(),
    };

    match register_user(&state, req).await {
        Ok((_, jar)) => {
            let dest = sanitize_next_path(next.as_deref());
            (jar, Redirect::to(&dest)).into_response()
        }
        Err(err) => {
            let msg = format_app_error_for_ui(&err);
            let location = build_auth_error_redirect(
                "/register",
                &msg,
                &email,
                Some(&username),
                next.as_deref(),
            );
            Redirect::to(&location).into_response()
        }
    }
}

pub async fn logout_form(jar: CookieJar) -> Response {
    let cleared = clear_auth_cookie(jar);
    (cleared, Redirect::to("/")).into_response()
}
