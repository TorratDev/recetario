use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::{DateTime, Utc};
use recetario_core::{
    AddRecipeToCollectionRequest, Collection, CreateCollectionRequest, UpdateCollectionRequest,
};
use sqlx::Row;
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::error::AppError;
use crate::AppState;

fn parse_dt(raw: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(raw)
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now())
}

async fn load_collection(pool: &sqlx::SqlitePool, id: &str) -> Result<Collection, AppError> {
    let row = sqlx::query(
        "SELECT id, user_id, name, description, is_public, created_at, updated_at
         FROM collections WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Collection not found".to_string()))?;

    let recipe_ids: Vec<String> = sqlx::query_scalar(
        "SELECT recipe_id FROM collection_recipes WHERE collection_id = ? ORDER BY recipe_id ASC",
    )
    .bind(id)
    .fetch_all(pool)
    .await?;

    let is_public: i64 = row.try_get("is_public")?;
    let created_at: String = row.try_get("created_at")?;
    let updated_at: String = row.try_get("updated_at")?;

    Ok(Collection {
        id: row.try_get("id")?,
        user_id: row.try_get("user_id")?,
        name: row.try_get("name")?,
        description: row.try_get("description")?,
        is_public: is_public != 0,
        recipe_ids,
        created_at: parse_dt(&created_at),
        updated_at: parse_dt(&updated_at),
    })
}

async fn ensure_owned_collection(
    pool: &sqlx::SqlitePool,
    id: &str,
    user_id: &str,
) -> Result<Collection, AppError> {
    let c = load_collection(pool, id).await?;
    if c.user_id != user_id {
        return Err(AppError::NotFound("Collection not found".to_string()));
    }
    Ok(c)
}

pub async fn list_collections(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<Vec<Collection>>, AppError> {
    let rows = sqlx::query(
        "SELECT id, user_id, name, description, is_public, created_at, updated_at
         FROM collections WHERE user_id = ? ORDER BY created_at DESC",
    )
    .bind(&auth.user_id)
    .fetch_all(&state.pool)
    .await?;

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let id: String = row.try_get("id")?;
        let is_public: i64 = row.try_get("is_public")?;
        let created_at: String = row.try_get("created_at")?;
        let updated_at: String = row.try_get("updated_at")?;
        let recipe_ids: Vec<String> = sqlx::query_scalar(
            "SELECT recipe_id FROM collection_recipes WHERE collection_id = ? ORDER BY recipe_id ASC",
        )
        .bind(&id)
        .fetch_all(&state.pool)
        .await?;
        out.push(Collection {
            id,
            user_id: row.try_get("user_id")?,
            name: row.try_get("name")?,
            description: row.try_get("description")?,
            is_public: is_public != 0,
            recipe_ids,
            created_at: parse_dt(&created_at),
            updated_at: parse_dt(&updated_at),
        });
    }
    Ok(Json(out))
}

pub async fn create_collection(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(req): Json<CreateCollectionRequest>,
) -> Result<(StatusCode, Json<Collection>), AppError> {
    if let Err(errs) = req.validate() {
        return Err(AppError::Validation(errs));
    }

    let id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();
    sqlx::query(
        "INSERT INTO collections (id, user_id, name, description, is_public, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&auth.user_id)
    .bind(req.name.trim())
    .bind(req.description.trim())
    .bind(if req.is_public { 1_i64 } else { 0_i64 })
    .bind(&now)
    .bind(&now)
    .execute(&state.pool)
    .await?;

    let created = load_collection(&state.pool, &id).await?;
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn get_collection(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<Collection>, AppError> {
    let c = load_collection(&state.pool, &id).await?;
    if c.user_id != auth.user_id && !c.is_public {
        return Err(AppError::NotFound("Collection not found".to_string()));
    }
    Ok(Json(c))
}

pub async fn update_collection(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(req): Json<UpdateCollectionRequest>,
) -> Result<Json<Collection>, AppError> {
    if let Err(errs) = req.validate() {
        return Err(AppError::Validation(errs));
    }
    ensure_owned_collection(&state.pool, &id, &auth.user_id).await?;

    let now = Utc::now().to_rfc3339();
    sqlx::query(
        "UPDATE collections SET name = ?, description = ?, is_public = ?, updated_at = ? WHERE id = ?",
    )
    .bind(req.name.trim())
    .bind(req.description.trim())
    .bind(if req.is_public { 1_i64 } else { 0_i64 })
    .bind(&now)
    .bind(&id)
    .execute(&state.pool)
    .await?;

    let updated = load_collection(&state.pool, &id).await?;
    Ok(Json(updated))
}

pub async fn delete_collection(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    ensure_owned_collection(&state.pool, &id, &auth.user_id).await?;
    sqlx::query("DELETE FROM collections WHERE id = ?")
        .bind(&id)
        .execute(&state.pool)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn add_recipe(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(req): Json<AddRecipeToCollectionRequest>,
) -> Result<StatusCode, AppError> {
    if req.recipe_id.trim().is_empty() {
        return Err(AppError::BadRequest("recipe_id is required".to_string()));
    }
    ensure_owned_collection(&state.pool, &id, &auth.user_id).await?;

    let exists: Option<i64> = sqlx::query_scalar("SELECT 1 FROM recipes WHERE id = ?")
        .bind(req.recipe_id.trim())
        .fetch_optional(&state.pool)
        .await?;
    if exists.is_none() {
        return Err(AppError::NotFound("Recipe not found".to_string()));
    }

    sqlx::query(
        "INSERT OR IGNORE INTO collection_recipes (collection_id, recipe_id) VALUES (?, ?)",
    )
    .bind(&id)
    .bind(req.recipe_id.trim())
    .execute(&state.pool)
    .await?;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn remove_recipe(
    State(state): State<AppState>,
    auth: AuthUser,
    Path((id, recipe_id)): Path<(String, String)>,
) -> Result<StatusCode, AppError> {
    ensure_owned_collection(&state.pool, &id, &auth.user_id).await?;
    sqlx::query("DELETE FROM collection_recipes WHERE collection_id = ? AND recipe_id = ?")
        .bind(&id)
        .bind(&recipe_id)
        .execute(&state.pool)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
