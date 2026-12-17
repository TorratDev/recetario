use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::{DateTime, Utc};
use recetario_core::{
    BatchCreateRecipesRequest, BatchCreateRecipesResponse, CreateRecipeRequest, Difficulty,
    Ingredient, Instruction, Paginated, RecipeDetail, RecipeSearchQuery, RecipeSummary,
    ShareLinkResponse, UpdateRecipeRequest,
};
use sqlx::{QueryBuilder, Row, Sqlite};
use uuid::Uuid;

use crate::auth::{AuthUser, OptionalAuthUser};
use crate::error::AppError;
use crate::AppState;

fn parse_dt(raw: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(raw)
        .map(|dt| dt.with_timezone(&Utc))
        .unwrap_or_else(|_| Utc::now())
}

fn normalize_tags(tags: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    for t in tags {
        let trimmed = t.trim().to_ascii_lowercase();
        if !trimmed.is_empty() && !out.contains(&trimmed) {
            out.push(trimmed);
        }
    }
    out
}

async fn load_recipe_tags(pool: &sqlx::SqlitePool, recipe_id: &str) -> Result<Vec<String>, AppError> {
    let tags: Vec<String> = sqlx::query_scalar(
        "SELECT tag FROM recipe_tags WHERE recipe_id = ? ORDER BY tag ASC",
    )
    .bind(recipe_id)
    .fetch_all(pool)
    .await?;
    Ok(tags)
}

pub async fn load_recipe_detail(
    pool: &sqlx::SqlitePool,
    recipe_id: &str,
    viewer_id: Option<&str>,
) -> Result<RecipeDetail, AppError> {
    let row = sqlx::query(
        "SELECT id, user_id, title, description, prep_time, cook_time, servings,
                difficulty, category, cuisine, image_url, share_token, source_scan_upload_id,
                created_at, updated_at
         FROM recipes WHERE id = ?",
    )
    .bind(recipe_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| AppError::NotFound("Recipe not found".to_string()))?;

    let user_id: String = row.try_get("user_id")?;
    let diff_str: String = row.try_get("difficulty")?;
    let difficulty = Difficulty::parse(&diff_str).unwrap_or(Difficulty::Medium);

    let ing_rows = sqlx::query(
        "SELECT id, name, quantity, unit, amount_text, notes, position
         FROM ingredients WHERE recipe_id = ? ORDER BY position ASC",
    )
    .bind(recipe_id)
    .fetch_all(pool)
    .await?;

    let mut ingredients = Vec::with_capacity(ing_rows.len());
    for r in ing_rows {
        ingredients.push(Ingredient {
            id: r.try_get("id")?,
            name: r.try_get("name")?,
            quantity: r.try_get("quantity")?,
            unit: r.try_get("unit")?,
            amount_text: r.try_get("amount_text")?,
            notes: r.try_get("notes")?,
            position: r.try_get("position")?,
        });
    }

    let inst_rows = sqlx::query(
        "SELECT id, text, position, duration_minutes, temperature
         FROM instructions WHERE recipe_id = ? ORDER BY position ASC",
    )
    .bind(recipe_id)
    .fetch_all(pool)
    .await?;

    let mut instructions = Vec::with_capacity(inst_rows.len());
    for r in inst_rows {
        instructions.push(Instruction {
            id: r.try_get("id")?,
            text: r.try_get("text")?,
            position: r.try_get("position")?,
            duration_minutes: r.try_get("duration_minutes")?,
            temperature: r.try_get("temperature")?,
        });
    }

    let tags = load_recipe_tags(pool, recipe_id).await?;
    let created_at: String = row.try_get("created_at")?;
    let updated_at: String = row.try_get("updated_at")?;

    Ok(RecipeDetail {
        id: row.try_get("id")?,
        is_owner: viewer_id == Some(user_id.as_str()),
        user_id,
        title: row.try_get("title")?,
        description: row.try_get("description")?,
        prep_time: row.try_get("prep_time")?,
        cook_time: row.try_get("cook_time")?,
        servings: row.try_get("servings")?,
        difficulty,
        category: row.try_get("category")?,
        cuisine: row.try_get("cuisine")?,
        image_url: row.try_get("image_url")?,
        share_token: row.try_get("share_token")?,
        source_scan_upload_id: row.try_get("source_scan_upload_id")?,
        ingredients,
        instructions,
        tags,
        created_at: parse_dt(&created_at),
        updated_at: parse_dt(&updated_at),
    })
}

fn push_filters(qb: &mut QueryBuilder<'_, Sqlite>, q: &RecipeSearchQuery) {
    qb.push(" WHERE 1=1");
    if let Some(search) = q.q.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let pattern = format!("%{search}%");
        qb.push(" AND (title LIKE ")
            .push_bind(pattern.clone())
            .push(" OR description LIKE ")
            .push_bind(pattern.clone())
            .push(" OR EXISTS (SELECT 1 FROM ingredients i WHERE i.recipe_id = recipes.id AND i.name LIKE ")
            .push_bind(pattern)
            .push("))");
    }
    if let Some(diff) = q.difficulty {
        qb.push(" AND difficulty = ").push_bind(diff.as_str());
    }
    if let Some(max_cook) = q.max_cook_time.filter(|&v| v > 0) {
        qb.push(" AND cook_time <= ").push_bind(max_cook);
    }
    if let Some(cat) = q.category.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        qb.push(" AND category = ").push_bind(cat.to_string());
    }
    if let Some(cuisine) = q.cuisine.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        qb.push(" AND cuisine = ").push_bind(cuisine.to_string());
    }
    if let Some(tag) = q.tag.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        qb.push(" AND EXISTS (SELECT 1 FROM recipe_tags rt WHERE rt.recipe_id = recipes.id AND rt.tag = ")
            .push_bind(tag.to_ascii_lowercase())
            .push(")");
    }
}

async fn ensure_owner_or_admin(
    pool: &sqlx::SqlitePool,
    recipe_id: &str,
    auth: &AuthUser,
) -> Result<(), AppError> {
    let owner_id: String = sqlx::query_scalar("SELECT user_id FROM recipes WHERE id = ?")
        .bind(recipe_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Recipe not found".to_string()))?;

    if owner_id != auth.user_id && !auth.is_admin {
        return Err(AppError::Forbidden(
            "You do not have permission to modify this recipe".to_string(),
        ));
    }
    Ok(())
}

pub async fn list_recipes(
    State(state): State<AppState>,
    OptionalAuthUser(viewer): OptionalAuthUser,
    Query(query): Query<RecipeSearchQuery>,
) -> Result<Json<Paginated<RecipeSummary>>, AppError> {
    let limit = query.limit.unwrap_or(20).clamp(1, 100);
    let offset = query.offset.unwrap_or(0).max(0);
    let viewer_id = viewer.as_ref().map(|u| u.user_id.as_str());

    let mut count_qb = QueryBuilder::<Sqlite>::new("SELECT COUNT(*) FROM recipes");
    push_filters(&mut count_qb, &query);
    let total: i64 = count_qb.build_query_scalar().fetch_one(&state.pool).await?;

    let mut qb = QueryBuilder::<Sqlite>::new(
        "SELECT id, user_id, title, description, prep_time, cook_time, servings,
                difficulty, category, cuisine, image_url, created_at, updated_at
         FROM recipes",
    );
    push_filters(&mut qb, &query);
    qb.push(" ORDER BY created_at DESC LIMIT ")
        .push_bind(limit)
        .push(" OFFSET ")
        .push_bind(offset);

    let rows = qb.build().fetch_all(&state.pool).await?;
    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        let id: String = row.try_get("id")?;
        let user_id: String = row.try_get("user_id")?;
        let diff_str: String = row.try_get("difficulty")?;
        let difficulty = Difficulty::parse(&diff_str).unwrap_or(Difficulty::Medium);
        let tags = load_recipe_tags(&state.pool, &id).await?;
        let created_at: String = row.try_get("created_at")?;
        let updated_at: String = row.try_get("updated_at")?;

        items.push(RecipeSummary {
            id,
            is_owner: viewer_id == Some(user_id.as_str()),
            user_id,
            title: row.try_get("title")?,
            description: row.try_get("description")?,
            prep_time: row.try_get("prep_time")?,
            cook_time: row.try_get("cook_time")?,
            servings: row.try_get("servings")?,
            difficulty,
            category: row.try_get("category")?,
            cuisine: row.try_get("cuisine")?,
            image_url: row.try_get("image_url")?,
            tags,
            created_at: parse_dt(&created_at),
            updated_at: parse_dt(&updated_at),
        });
    }

    Ok(Json(Paginated {
        items,
        total,
        limit,
        offset,
    }))
}

pub async fn get_recipe(
    State(state): State<AppState>,
    OptionalAuthUser(viewer): OptionalAuthUser,
    Path(id): Path<String>,
) -> Result<Json<RecipeDetail>, AppError> {
    let viewer_id = viewer.as_ref().map(|u| u.user_id.as_str());
    let recipe = load_recipe_detail(&state.pool, &id, viewer_id).await?;
    Ok(Json(recipe))
}

async fn insert_recipe_in_tx(
    tx: &mut sqlx::Transaction<'_, Sqlite>,
    user_id: &str,
    req: &CreateRecipeRequest,
) -> Result<String, AppError> {
    let id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();
    let tags = normalize_tags(&req.tags);

    sqlx::query(
        "INSERT INTO recipes (id, user_id, title, description, prep_time, cook_time, servings, difficulty, category, cuisine, image_url, source_scan_upload_id, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(user_id)
    .bind(req.title.trim())
    .bind(req.description.trim())
    .bind(req.prep_time)
    .bind(req.cook_time)
    .bind(req.servings)
    .bind(req.difficulty.as_str())
    .bind(req.category.trim())
    .bind(req.cuisine.trim())
    .bind(req.image_url.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(req.source_scan_upload_id.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(&now)
    .bind(&now)
    .execute(&mut **tx)
    .await?;

    for (idx, ing) in req.ingredients.iter().enumerate() {
        sqlx::query(
            "INSERT INTO ingredients (id, recipe_id, name, quantity, unit, amount_text, notes, position)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(Uuid::new_v4().to_string())
        .bind(&id)
        .bind(ing.name.trim())
        .bind(ing.quantity)
        .bind(ing.unit.trim())
        .bind(ing.amount_text.trim())
        .bind(ing.notes.as_deref().map(str::trim).filter(|s| !s.is_empty()))
        .bind((idx + 1) as i32)
        .execute(&mut **tx)
        .await?;
    }

    for (idx, inst) in req.instructions.iter().enumerate() {
        sqlx::query(
            "INSERT INTO instructions (id, recipe_id, text, position, duration_minutes, temperature)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(Uuid::new_v4().to_string())
        .bind(&id)
        .bind(inst.text.trim())
        .bind((idx + 1) as i32)
        .bind(inst.duration_minutes)
        .bind(inst.temperature)
        .execute(&mut **tx)
        .await?;
    }

    for tag in &tags {
        sqlx::query("INSERT INTO recipe_tags (recipe_id, tag) VALUES (?, ?)")
            .bind(&id)
            .bind(tag)
            .execute(&mut **tx)
            .await?;
    }

    Ok(id)
}

pub async fn create_recipe(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(req): Json<CreateRecipeRequest>,
) -> Result<(StatusCode, Json<RecipeDetail>), AppError> {
    if let Err(errs) = req.validate() {
        return Err(AppError::Validation(errs));
    }

    let mut tx = state.pool.begin().await?;
    let id = insert_recipe_in_tx(&mut tx, &auth.user_id, &req).await?;
    tx.commit().await?;

    let detail = load_recipe_detail(&state.pool, &id, Some(&auth.user_id)).await?;
    Ok((StatusCode::CREATED, Json(detail)))
}

pub async fn create_recipes_batch(
    State(state): State<AppState>,
    auth: AuthUser,
    Json(req): Json<BatchCreateRecipesRequest>,
) -> Result<(StatusCode, Json<BatchCreateRecipesResponse>), AppError> {
    if let Err(errs) = req.validate() {
        return Err(AppError::Validation(errs));
    }

    let mut tx = state.pool.begin().await?;
    let mut created_ids = Vec::with_capacity(req.recipes.len());
    for recipe in &req.recipes {
        let id = insert_recipe_in_tx(&mut tx, &auth.user_id, recipe).await?;
        created_ids.push(id);
    }
    tx.commit().await?;

    let mut recipes = Vec::with_capacity(created_ids.len());
    for id in &created_ids {
        recipes.push(load_recipe_detail(&state.pool, id, Some(&auth.user_id)).await?);
    }

    Ok((StatusCode::CREATED, Json(BatchCreateRecipesResponse { recipes })))
}

pub async fn update_recipe(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
    Json(req): Json<UpdateRecipeRequest>,
) -> Result<Json<RecipeDetail>, AppError> {
    if let Err(errs) = req.validate() {
        return Err(AppError::Validation(errs));
    }

    ensure_owner_or_admin(&state.pool, &id, &auth).await?;

    let now = Utc::now().to_rfc3339();
    let tags = normalize_tags(&req.tags);

    let mut tx = state.pool.begin().await?;
    sqlx::query(
        "UPDATE recipes
         SET title = ?, description = ?, prep_time = ?, cook_time = ?, servings = ?,
             difficulty = ?, category = ?, cuisine = ?, image_url = ?, source_scan_upload_id = ?, updated_at = ?
         WHERE id = ?",
    )
    .bind(req.title.trim())
    .bind(req.description.trim())
    .bind(req.prep_time)
    .bind(req.cook_time)
    .bind(req.servings)
    .bind(req.difficulty.as_str())
    .bind(req.category.trim())
    .bind(req.cuisine.trim())
    .bind(req.image_url.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(req.source_scan_upload_id.as_deref().map(str::trim).filter(|s| !s.is_empty()))
    .bind(&now)
    .bind(&id)
    .execute(&mut *tx)
    .await?;

    sqlx::query("DELETE FROM ingredients WHERE recipe_id = ?")
        .bind(&id)
        .execute(&mut *tx)
        .await?;
    for (idx, ing) in req.ingredients.iter().enumerate() {
        sqlx::query(
            "INSERT INTO ingredients (id, recipe_id, name, quantity, unit, amount_text, notes, position)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
        )
        .bind(Uuid::new_v4().to_string())
        .bind(&id)
        .bind(ing.name.trim())
        .bind(ing.quantity)
        .bind(ing.unit.trim())
        .bind(ing.amount_text.trim())
        .bind(ing.notes.as_deref().map(str::trim).filter(|s| !s.is_empty()))
        .bind((idx + 1) as i32)
        .execute(&mut *tx)
        .await?;
    }

    sqlx::query("DELETE FROM instructions WHERE recipe_id = ?")
        .bind(&id)
        .execute(&mut *tx)
        .await?;
    for (idx, inst) in req.instructions.iter().enumerate() {
        sqlx::query(
            "INSERT INTO instructions (id, recipe_id, text, position, duration_minutes, temperature)
             VALUES (?, ?, ?, ?, ?, ?)",
        )
        .bind(Uuid::new_v4().to_string())
        .bind(&id)
        .bind(inst.text.trim())
        .bind((idx + 1) as i32)
        .bind(inst.duration_minutes)
        .bind(inst.temperature)
        .execute(&mut *tx)
        .await?;
    }

    sqlx::query("DELETE FROM recipe_tags WHERE recipe_id = ?")
        .bind(&id)
        .execute(&mut *tx)
        .await?;
    for tag in &tags {
        sqlx::query("INSERT INTO recipe_tags (recipe_id, tag) VALUES (?, ?)")
            .bind(&id)
            .bind(tag)
            .execute(&mut *tx)
            .await?;
    }

    tx.commit().await?;

    let detail = load_recipe_detail(&state.pool, &id, Some(&auth.user_id)).await?;
    Ok(Json(detail))
}

pub async fn delete_recipe(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    ensure_owner_or_admin(&state.pool, &id, &auth).await?;

    sqlx::query("DELETE FROM recipes WHERE id = ?")
        .bind(&id)
        .execute(&state.pool)
        .await?;

    Ok(StatusCode::NO_CONTENT)
}

pub async fn create_share_link(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
) -> Result<Json<ShareLinkResponse>, AppError> {
    ensure_owner_or_admin(&state.pool, &id, &auth).await?;

    let existing: Option<String> =
        sqlx::query_scalar("SELECT share_token FROM recipes WHERE id = ?")
            .bind(&id)
            .fetch_one(&state.pool)
            .await?;

    let share_token = match existing {
        Some(t) if !t.is_empty() => t,
        _ => {
            let token = Uuid::new_v4().simple().to_string();
            sqlx::query("UPDATE recipes SET share_token = ? WHERE id = ?")
                .bind(&token)
                .bind(&id)
                .execute(&state.pool)
                .await?;
            token
        }
    };

    Ok(Json(ShareLinkResponse {
        share_path: format!("/api/v1/shared/{share_token}"),
        share_token,
    }))
}

pub async fn revoke_share_link(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    ensure_owner_or_admin(&state.pool, &id, &auth).await?;
    sqlx::query("UPDATE recipes SET share_token = NULL WHERE id = ?")
        .bind(&id)
        .execute(&state.pool)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn get_shared_recipe(
    State(state): State<AppState>,
    Path(token): Path<String>,
) -> Result<Json<RecipeDetail>, AppError> {
    let recipe_id: String =
        sqlx::query_scalar("SELECT id FROM recipes WHERE share_token = ?")
            .bind(&token)
            .fetch_optional(&state.pool)
            .await?
            .ok_or_else(|| AppError::NotFound("Shared recipe not found".to_string()))?;

    let detail = load_recipe_detail(&state.pool, &recipe_id, None).await?;
    Ok(Json(detail))
}
