use axum::extract::State;
use axum::Json;
use chrono::{DateTime, Utc};
use recetario_core::{UpdateProfileRequest, UserPublic};
use sqlx::Row;

use crate::auth::AuthUser;
use crate::error::AppError;
use crate::AppState;

async fn fetch_user(state: &AppState, user_id: &str) -> Result<UserPublic, AppError> {
    let row = sqlx::query(
        "SELECT id, email, username, first_name, last_name, avatar_url, is_admin, created_at
         FROM users WHERE id = ?",
    )
    .bind(user_id)
    .fetch_optional(&state.pool)
    .await?
    .ok_or_else(|| AppError::NotFound("User not found".to_string()))?;

    let is_admin: i64 = row.try_get("is_admin")?;
    let created_at_str: String = row.try_get("created_at")?;
    let created_at = DateTime::parse_from_rfc3339(&created_at_str)
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now());

    Ok(UserPublic {
        id: row.try_get("id")?,
        email: row.try_get("email")?,
        username: row.try_get("username")?,
        first_name: row.try_get("first_name")?,
        last_name: row.try_get("last_name")?,
        avatar_url: row.try_get("avatar_url")?,
        is_admin: is_admin != 0,
        created_at,
    })
}

pub async fn get_me(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<UserPublic>, AppError> {
    let user = fetch_user(&state, &auth.user_id).await?;
    Ok(Json(user))
}

pub async fn update_me(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(req): Json<UpdateProfileRequest>,
) -> Result<Json<UserPublic>, AppError> {
    let now = Utc::now().to_rfc3339();
    sqlx::query(
        "UPDATE users SET first_name = ?, last_name = ?, avatar_url = ?, updated_at = ? WHERE id = ?",
    )
    .bind(req.first_name.trim())
    .bind(req.last_name.trim())
    .bind(req.avatar_url.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(&now)
    .bind(&auth.user_id)
    .execute(&state.pool)
    .await?;

    let user = fetch_user(&state, &auth.user_id).await?;
    Ok(Json(user))
}
