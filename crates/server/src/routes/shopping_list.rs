use std::collections::HashSet;

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::{DateTime, Utc};
use recetario_core::{
    AddRecipeToShoppingListRequest, AddShoppingItemRequest, ShoppingListItem,
    ToggleShoppingItemRequest,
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

fn row_to_item(row: &sqlx::sqlite::SqliteRow) -> Result<ShoppingListItem, sqlx::Error> {
    let checked: i64 = row.try_get("checked")?;
    let created_at: String = row.try_get("created_at")?;
    Ok(ShoppingListItem {
        id: row.try_get("id")?,
        user_id: row.try_get("user_id")?,
        recipe_id: row.try_get("recipe_id")?,
        name: row.try_get("name")?,
        quantity: row.try_get("quantity")?,
        unit: row.try_get("unit")?,
        amount_text: row.try_get("amount_text")?,
        checked: checked != 0,
        position: row.try_get("position")?,
        created_at: parse_dt(&created_at),
    })
}

pub async fn list_items(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<Json<Vec<ShoppingListItem>>, AppError> {
    let rows = sqlx::query(
        "SELECT id, user_id, recipe_id, name, quantity, unit, amount_text, checked, position, created_at
         FROM shopping_list_items
         WHERE user_id = ?
         ORDER BY checked ASC, position ASC, created_at ASC",
    )
    .bind(&auth.user_id)
    .fetch_all(&state.pool)
    .await?;

    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        items.push(row_to_item(&row)?);
    }
    Ok(Json(items))
}

pub async fn add_item(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(req): Json<AddShoppingItemRequest>,
) -> Result<(StatusCode, Json<ShoppingListItem>), AppError> {
    if req.name.trim().is_empty() {
        return Err(AppError::BadRequest("Item name is required".to_string()));
    }

    let next_pos: i32 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(position), 0) + 1 FROM shopping_list_items WHERE user_id = ?",
    )
    .bind(&auth.user_id)
    .fetch_one(&state.pool)
    .await?;

    let id = Uuid::new_v4().to_string();
    let now = Utc::now();

    sqlx::query(
        "INSERT INTO shopping_list_items (id, user_id, recipe_id, name, quantity, unit, amount_text, checked, position, created_at)
         VALUES (?, ?, NULL, ?, ?, ?, ?, 0, ?, ?)",
    )
    .bind(&id)
    .bind(&auth.user_id)
    .bind(req.name.trim())
    .bind(req.quantity)
    .bind(req.unit.trim())
    .bind(req.amount_text.trim())
    .bind(next_pos)
    .bind(now.to_rfc3339())
    .execute(&state.pool)
    .await?;

    Ok((
        StatusCode::CREATED,
        Json(ShoppingListItem {
            id,
            user_id: auth.user_id,
            recipe_id: None,
            name: req.name.trim().to_string(),
            quantity: req.quantity,
            unit: req.unit.trim().to_string(),
            amount_text: req.amount_text.trim().to_string(),
            checked: false,
            position: next_pos,
            created_at: now,
        }),
    ))
}

pub async fn add_from_recipe(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(req): Json<AddRecipeToShoppingListRequest>,
) -> Result<(StatusCode, Json<Vec<ShoppingListItem>>), AppError> {
    let recipe_id = req.recipe_id.trim();
    let exists: Option<i64> = sqlx::query_scalar("SELECT 1 FROM recipes WHERE id = ?")
        .bind(recipe_id)
        .fetch_optional(&state.pool)
        .await?;
    if exists.is_none() {
        return Err(AppError::NotFound("Recipe not found".to_string()));
    }

    let candidate_names: Vec<String> = match req.ingredient_names {
        Some(names) => names,
        None => sqlx::query_scalar(
            "SELECT name FROM ingredients WHERE recipe_id = ? ORDER BY position ASC",
        )
        .bind(recipe_id)
        .fetch_all(&state.pool)
        .await?,
    };

    let existing_rows: Vec<String> = sqlx::query_scalar(
        "SELECT name FROM shopping_list_items WHERE user_id = ? AND checked = 0",
    )
    .bind(&auth.user_id)
    .fetch_all(&state.pool)
    .await?;

    let mut existing: HashSet<String> = existing_rows
        .into_iter()
        .map(|s| s.trim().to_lowercase())
        .collect();

    let mut next_pos: i32 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(position), 0) + 1 FROM shopping_list_items WHERE user_id = ?",
    )
    .bind(&auth.user_id)
    .fetch_one(&state.pool)
    .await?;

    let now = Utc::now();
    let mut tx = state.pool.begin().await?;
    let mut created = Vec::new();

    for raw_name in candidate_names {
        let name = raw_name.trim().to_string();
        if name.is_empty() {
            continue;
        }
        let norm = name.to_lowercase();
        if !existing.insert(norm) {
            continue;
        }

        let item_id = Uuid::new_v4().to_string();
        sqlx::query(
            "INSERT INTO shopping_list_items (id, user_id, recipe_id, name, quantity, unit, amount_text, checked, position, created_at)
             VALUES (?, ?, ?, ?, NULL, '', '', 0, ?, ?)",
        )
        .bind(&item_id)
        .bind(&auth.user_id)
        .bind(recipe_id)
        .bind(&name)
        .bind(next_pos)
        .bind(now.to_rfc3339())
        .execute(&mut *tx)
        .await?;

        created.push(ShoppingListItem {
            id: item_id,
            user_id: auth.user_id.clone(),
            recipe_id: Some(recipe_id.to_string()),
            name,
            quantity: None,
            unit: String::new(),
            amount_text: String::new(),
            checked: false,
            position: next_pos,
            created_at: now,
        });
        next_pos += 1;
    }

    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(created)))
}

pub async fn toggle_item(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(req): Json<ToggleShoppingItemRequest>,
) -> Result<Json<ShoppingListItem>, AppError> {
    let res = sqlx::query(
        "UPDATE shopping_list_items SET checked = ? WHERE id = ? AND user_id = ?",
    )
    .bind(if req.checked { 1_i64 } else { 0_i64 })
    .bind(&id)
    .bind(&auth.user_id)
    .execute(&state.pool)
    .await?;

    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("Shopping list item not found".to_string()));
    }

    let row = sqlx::query(
        "SELECT id, user_id, recipe_id, name, quantity, unit, amount_text, checked, position, created_at
         FROM shopping_list_items WHERE id = ?",
    )
    .bind(&id)
    .fetch_one(&state.pool)
    .await?;

    Ok(Json(row_to_item(&row)?))
}

pub async fn delete_item(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    let res = sqlx::query("DELETE FROM shopping_list_items WHERE id = ? AND user_id = ?")
        .bind(&id)
        .bind(&auth.user_id)
        .execute(&state.pool)
        .await?;

    if res.rows_affected() == 0 {
        return Err(AppError::NotFound("Shopping list item not found".to_string()));
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn clear_checked(
    State(state): State<AppState>,
    auth: AuthUser,
) -> Result<StatusCode, AppError> {
    sqlx::query("DELETE FROM shopping_list_items WHERE user_id = ? AND checked = 1")
        .bind(&auth.user_id)
        .execute(&state.pool)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
