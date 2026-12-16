use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use axum_extra::extract::cookie::{Cookie, CookieJar, SameSite};
use chrono::{DateTime, Duration, Utc};
use recetario_core::{AuthResponse, LoginRequest, RefreshRequest, RegisterRequest, UserPublic};
use sqlx::Row;
use uuid::Uuid;

use crate::auth::{
    ACCESS_TOKEN_TTL_SECONDS, AUTH_COOKIE_NAME, REFRESH_TOKEN_TTL_DAYS, generate_access_token,
    hash_password, hash_refresh_token, verify_password,
};
use crate::error::AppError;
use crate::AppState;

fn build_auth_cookie(token: String) -> Cookie<'static> {
    Cookie::build((AUTH_COOKIE_NAME, token))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .max_age(time::Duration::seconds(ACCESS_TOKEN_TTL_SECONDS))
        .build()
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

pub async fn register(
    State(state): State<AppState>,
    Json(mut req): Json<RegisterRequest>,
) -> Result<(StatusCode, CookieJar, Json<AuthResponse>), AppError> {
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
            "Email or username is already registered".to_string(),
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
            AppError::Conflict("Email or username is already registered".to_string())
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

    let (resp, jar) = issue_session(&state, user).await?;
    Ok((StatusCode::CREATED, jar, Json(resp)))
}

pub async fn login(
    State(state): State<AppState>,
    Json(mut req): Json<LoginRequest>,
) -> Result<(StatusCode, CookieJar, Json<AuthResponse>), AppError> {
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

    let (resp, jar) = issue_session(&state, user).await?;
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

    let cleared = jar.remove(Cookie::build((AUTH_COOKIE_NAME, "")).path("/").build());
    Ok((StatusCode::NO_CONTENT, cleared))
}
