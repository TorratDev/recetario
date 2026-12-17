use leptos::prelude::*;
use leptos::server_fn::codec::Json;
use recetario_core::{
    AddShoppingItemRequest, Collection, CollectionDetail, CreateCollectionRequest,
    CreateRecipeRequest, RecipeDetail, RecipeSummary, ShareLinkResponse, ShoppingListItem,
    UpdateCollectionRequest, UserPublic,
};

#[cfg(feature = "ssr")]
mod ssr_helpers {
    use chrono::{DateTime, Utc};
    use leptos::prelude::*;
    use recetario_core::{
        Collection, CurrentUser, Difficulty, Ingredient, Instruction, RecipeDetail, RecipeSummary,
        ShoppingListItem,
    };
    use sqlx::{Row, SqlitePool};

    pub fn pool() -> Result<SqlitePool, ServerFnError> {
        use_context::<SqlitePool>()
            .ok_or_else(|| ServerFnError::new("Base de datos no disponible en el contexto"))
    }

    pub fn require_user() -> Result<CurrentUser, ServerFnError> {
        use_context::<Option<CurrentUser>>()
            .flatten()
            .ok_or_else(|| ServerFnError::new("Debes iniciar sesión para realizar esta acción"))
    }

    pub fn optional_user() -> Option<CurrentUser> {
        use_context::<Option<CurrentUser>>().flatten()
    }

    pub fn parse_dt(raw: &str) -> DateTime<Utc> {
        DateTime::parse_from_rfc3339(raw)
            .map(|dt| dt.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now())
    }

    pub async fn load_tags(pool: &SqlitePool, recipe_id: &str) -> Result<Vec<String>, ServerFnError> {
        sqlx::query_scalar("SELECT tag FROM recipe_tags WHERE recipe_id = ? ORDER BY tag ASC")
            .bind(recipe_id)
            .fetch_all(pool)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))
    }

    pub async fn load_recipe_detail(
        pool: &SqlitePool,
        recipe_id: &str,
        viewer_id: Option<&str>,
    ) -> Result<RecipeDetail, ServerFnError> {
        let row = sqlx::query(
            "SELECT id, user_id, title, description, prep_time, cook_time, servings,
                    difficulty, category, cuisine, image_url, share_token, source_scan_upload_id,
                    created_at, updated_at
             FROM recipes WHERE id = ?",
        )
        .bind(recipe_id)
        .fetch_optional(pool)
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?
        .ok_or_else(|| ServerFnError::new("Receta no encontrada"))?;

        let user_id: String = row.try_get("user_id").map_err(|e| ServerFnError::new(e.to_string()))?;
        let diff_str: String = row.try_get("difficulty").map_err(|e| ServerFnError::new(e.to_string()))?;
        let difficulty = Difficulty::parse(&diff_str).unwrap_or(Difficulty::Medium);

        let ing_rows = sqlx::query(
            "SELECT id, name, quantity, unit, amount_text, notes, position
             FROM ingredients WHERE recipe_id = ? ORDER BY position ASC",
        )
        .bind(recipe_id)
        .fetch_all(pool)
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;

        let mut ingredients = Vec::with_capacity(ing_rows.len());
        for r in ing_rows {
            ingredients.push(Ingredient {
                id: r.try_get("id").map_err(|e| ServerFnError::new(e.to_string()))?,
                name: r.try_get("name").map_err(|e| ServerFnError::new(e.to_string()))?,
                quantity: r.try_get("quantity").map_err(|e| ServerFnError::new(e.to_string()))?,
                unit: r.try_get("unit").map_err(|e| ServerFnError::new(e.to_string()))?,
                amount_text: r.try_get("amount_text").map_err(|e| ServerFnError::new(e.to_string()))?,
                notes: r.try_get("notes").map_err(|e| ServerFnError::new(e.to_string()))?,
                position: r.try_get("position").map_err(|e| ServerFnError::new(e.to_string()))?,
            });
        }

        let inst_rows = sqlx::query(
            "SELECT id, text, position, duration_minutes, temperature
             FROM instructions WHERE recipe_id = ? ORDER BY position ASC",
        )
        .bind(recipe_id)
        .fetch_all(pool)
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;

        let mut instructions = Vec::with_capacity(inst_rows.len());
        for r in inst_rows {
            instructions.push(Instruction {
                id: r.try_get("id").map_err(|e| ServerFnError::new(e.to_string()))?,
                text: r.try_get("text").map_err(|e| ServerFnError::new(e.to_string()))?,
                position: r.try_get("position").map_err(|e| ServerFnError::new(e.to_string()))?,
                duration_minutes: r.try_get("duration_minutes").map_err(|e| ServerFnError::new(e.to_string()))?,
                temperature: r.try_get("temperature").map_err(|e| ServerFnError::new(e.to_string()))?,
            });
        }

        let tags = load_tags(pool, recipe_id).await?;
        let created_at: String = row.try_get("created_at").map_err(|e| ServerFnError::new(e.to_string()))?;
        let updated_at: String = row.try_get("updated_at").map_err(|e| ServerFnError::new(e.to_string()))?;

        Ok(RecipeDetail {
            id: row.try_get("id").map_err(|e| ServerFnError::new(e.to_string()))?,
            is_owner: viewer_id == Some(user_id.as_str()),
            user_id,
            title: row.try_get("title").map_err(|e| ServerFnError::new(e.to_string()))?,
            description: row.try_get("description").map_err(|e| ServerFnError::new(e.to_string()))?,
            prep_time: row.try_get("prep_time").map_err(|e| ServerFnError::new(e.to_string()))?,
            cook_time: row.try_get("cook_time").map_err(|e| ServerFnError::new(e.to_string()))?,
            servings: row.try_get("servings").map_err(|e| ServerFnError::new(e.to_string()))?,
            difficulty,
            category: row.try_get("category").map_err(|e| ServerFnError::new(e.to_string()))?,
            cuisine: row.try_get("cuisine").map_err(|e| ServerFnError::new(e.to_string()))?,
            image_url: row.try_get("image_url").map_err(|e| ServerFnError::new(e.to_string()))?,
            share_token: row.try_get("share_token").map_err(|e| ServerFnError::new(e.to_string()))?,
            source_scan_upload_id: row
                .try_get("source_scan_upload_id")
                .map_err(|e| ServerFnError::new(e.to_string()))?,
            ingredients,
            instructions,
            tags,
            created_at: parse_dt(&created_at),
            updated_at: parse_dt(&updated_at),
        })
    }

    pub fn row_to_recipe_summary(
        row: &sqlx::sqlite::SqliteRow,
        tags: Vec<String>,
        viewer_id: Option<&str>,
    ) -> Result<RecipeSummary, ServerFnError> {
        let user_id: String = row.try_get("user_id").map_err(|e| ServerFnError::new(e.to_string()))?;
        let diff_str: String = row.try_get("difficulty").map_err(|e| ServerFnError::new(e.to_string()))?;
        let created_at: String = row.try_get("created_at").map_err(|e| ServerFnError::new(e.to_string()))?;
        let updated_at: String = row.try_get("updated_at").map_err(|e| ServerFnError::new(e.to_string()))?;
        Ok(RecipeSummary {
            id: row.try_get("id").map_err(|e| ServerFnError::new(e.to_string()))?,
            is_owner: viewer_id == Some(user_id.as_str()),
            user_id,
            title: row.try_get("title").map_err(|e| ServerFnError::new(e.to_string()))?,
            description: row.try_get("description").map_err(|e| ServerFnError::new(e.to_string()))?,
            prep_time: row.try_get("prep_time").map_err(|e| ServerFnError::new(e.to_string()))?,
            cook_time: row.try_get("cook_time").map_err(|e| ServerFnError::new(e.to_string()))?,
            servings: row.try_get("servings").map_err(|e| ServerFnError::new(e.to_string()))?,
            difficulty: Difficulty::parse(&diff_str).unwrap_or(Difficulty::Medium),
            category: row.try_get("category").map_err(|e| ServerFnError::new(e.to_string()))?,
            cuisine: row.try_get("cuisine").map_err(|e| ServerFnError::new(e.to_string()))?,
            image_url: row.try_get("image_url").map_err(|e| ServerFnError::new(e.to_string()))?,
            tags,
            created_at: parse_dt(&created_at),
            updated_at: parse_dt(&updated_at),
        })
    }

    pub async fn load_collection_recipe_ids(
        pool: &SqlitePool,
        collection_id: &str,
    ) -> Result<Vec<String>, ServerFnError> {
        sqlx::query_scalar(
            "SELECT recipe_id FROM collection_recipes WHERE collection_id = ? ORDER BY recipe_id ASC",
        )
        .bind(collection_id)
        .fetch_all(pool)
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))
    }

    pub fn row_to_collection(
        row: &sqlx::sqlite::SqliteRow,
        recipe_ids: Vec<String>,
    ) -> Result<Collection, ServerFnError> {
        let is_public: i64 = row.try_get("is_public").map_err(|e| ServerFnError::new(e.to_string()))?;
        let created_at: String = row.try_get("created_at").map_err(|e| ServerFnError::new(e.to_string()))?;
        let updated_at: String = row.try_get("updated_at").map_err(|e| ServerFnError::new(e.to_string()))?;
        Ok(Collection {
            id: row.try_get("id").map_err(|e| ServerFnError::new(e.to_string()))?,
            user_id: row.try_get("user_id").map_err(|e| ServerFnError::new(e.to_string()))?,
            name: row.try_get("name").map_err(|e| ServerFnError::new(e.to_string()))?,
            description: row.try_get("description").map_err(|e| ServerFnError::new(e.to_string()))?,
            is_public: is_public != 0,
            recipe_ids,
            created_at: parse_dt(&created_at),
            updated_at: parse_dt(&updated_at),
        })
    }

    pub async fn load_collection(
        pool: &SqlitePool,
        id: &str,
    ) -> Result<Collection, ServerFnError> {
        let row = sqlx::query(
            "SELECT id, user_id, name, description, is_public, created_at, updated_at
             FROM collections WHERE id = ?",
        )
        .bind(id)
        .fetch_optional(pool)
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?
        .ok_or_else(|| ServerFnError::new("Colección no encontrada"))?;

        let recipe_ids = load_collection_recipe_ids(pool, id).await?;
        row_to_collection(&row, recipe_ids)
    }

    pub async fn ensure_owned_collection(
        pool: &SqlitePool,
        id: &str,
        user_id: &str,
    ) -> Result<Collection, ServerFnError> {
        let c = load_collection(pool, id).await?;
        if c.user_id != user_id {
            return Err(ServerFnError::new("Colección no encontrada"));
        }
        Ok(c)
    }

    pub fn row_to_shopping_item(
        row: &sqlx::sqlite::SqliteRow,
    ) -> Result<ShoppingListItem, ServerFnError> {
        let checked: i64 = row.try_get("checked").map_err(|e| ServerFnError::new(e.to_string()))?;
        let created_at: String = row.try_get("created_at").map_err(|e| ServerFnError::new(e.to_string()))?;
        Ok(ShoppingListItem {
            id: row.try_get("id").map_err(|e| ServerFnError::new(e.to_string()))?,
            user_id: row.try_get("user_id").map_err(|e| ServerFnError::new(e.to_string()))?,
            recipe_id: row.try_get("recipe_id").map_err(|e| ServerFnError::new(e.to_string()))?,
            name: row.try_get("name").map_err(|e| ServerFnError::new(e.to_string()))?,
            quantity: row.try_get("quantity").map_err(|e| ServerFnError::new(e.to_string()))?,
            unit: row.try_get("unit").map_err(|e| ServerFnError::new(e.to_string()))?,
            amount_text: row.try_get("amount_text").map_err(|e| ServerFnError::new(e.to_string()))?,
            checked: checked != 0,
            position: row.try_get("position").map_err(|e| ServerFnError::new(e.to_string()))?,
            created_at: parse_dt(&created_at),
        })
    }

    pub async fn insert_recipe_in_tx(
        tx: &mut sqlx::Transaction<'_, sqlx::Sqlite>,
        user_id: &str,
        req: &super::CreateRecipeRequest,
    ) -> Result<String, ServerFnError> {
        use uuid::Uuid;

        let id = Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();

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
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;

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
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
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
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;
        }

        for tag in &req.tags {
            let t = tag.trim().to_ascii_lowercase();
            if !t.is_empty() {
                sqlx::query("INSERT OR IGNORE INTO recipe_tags (recipe_id, tag) VALUES (?, ?)")
                    .bind(&id)
                    .bind(t)
                    .execute(&mut **tx)
                    .await
                    .map_err(|e| ServerFnError::new(e.to_string()))?;
            }
        }

        Ok(id)
    }
}

#[server(prefix = "/fn")]
pub async fn get_current_user() -> Result<Option<UserPublic>, ServerFnError> {
    use sqlx::Row;
    let Some(user) = ssr_helpers::optional_user() else {
        return Ok(None);
    };
    let pool = ssr_helpers::pool()?;
    let row = sqlx::query(
        "SELECT id, email, username, first_name, last_name, avatar_url, is_admin, created_at
         FROM users WHERE id = ?",
    )
    .bind(&user.id)
    .fetch_optional(&pool)
    .await
    .map_err(|e| ServerFnError::new(e.to_string()))?;

    let Some(row) = row else {
        return Ok(None);
    };
    let is_admin: i64 = row.try_get("is_admin").map_err(|e| ServerFnError::new(e.to_string()))?;
    let created_at: String = row.try_get("created_at").map_err(|e| ServerFnError::new(e.to_string()))?;
    Ok(Some(UserPublic {
        id: row.try_get("id").map_err(|e| ServerFnError::new(e.to_string()))?,
        email: row.try_get("email").map_err(|e| ServerFnError::new(e.to_string()))?,
        username: row.try_get("username").map_err(|e| ServerFnError::new(e.to_string()))?,
        first_name: row.try_get("first_name").map_err(|e| ServerFnError::new(e.to_string()))?,
        last_name: row.try_get("last_name").map_err(|e| ServerFnError::new(e.to_string()))?,
        avatar_url: row.try_get("avatar_url").map_err(|e| ServerFnError::new(e.to_string()))?,
        is_admin: is_admin != 0,
        created_at: ssr_helpers::parse_dt(&created_at),
    }))
}

#[server(prefix = "/fn")]
pub async fn list_recipes_fn(
    q: Option<String>,
    difficulty: Option<String>,
) -> Result<Vec<RecipeSummary>, ServerFnError> {
    use recetario_core::Difficulty;
    use sqlx::{QueryBuilder, Row, Sqlite};

    let pool = ssr_helpers::pool()?;
    let viewer = ssr_helpers::optional_user();
    let viewer_id = viewer.as_ref().map(|u| u.id.as_str());

    let mut qb = QueryBuilder::<Sqlite>::new(
        "SELECT id, user_id, title, description, prep_time, cook_time, servings,
                difficulty, category, cuisine, image_url, created_at, updated_at
         FROM recipes WHERE 1=1",
    );
    if let Some(search) = q.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let pattern = format!("%{search}%");
        qb.push(" AND (title LIKE ")
            .push_bind(pattern.clone())
            .push(" OR description LIKE ")
            .push_bind(pattern)
            .push(")");
    }
    if let Some(diff) = difficulty.as_deref().and_then(Difficulty::parse) {
        qb.push(" AND difficulty = ").push_bind(diff.as_str());
    }
    qb.push(" ORDER BY created_at DESC LIMIT 50");

    let rows = qb
        .build()
        .fetch_all(&pool)
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let id: String = row.try_get("id").map_err(|e| ServerFnError::new(e.to_string()))?;
        let tags = ssr_helpers::load_tags(&pool, &id).await?;
        out.push(ssr_helpers::row_to_recipe_summary(&row, tags, viewer_id)?);
    }
    Ok(out)
}

#[server(prefix = "/fn")]
pub async fn get_recipe_fn(id: String) -> Result<RecipeDetail, ServerFnError> {
    let pool = ssr_helpers::pool()?;
    let viewer = ssr_helpers::optional_user();
    ssr_helpers::load_recipe_detail(&pool, &id, viewer.as_ref().map(|u| u.id.as_str())).await
}

#[server(prefix = "/fn", input = Json)]
pub async fn create_recipe_fn(req: CreateRecipeRequest) -> Result<RecipeDetail, ServerFnError> {
    let user = ssr_helpers::require_user()?;
    if let Err(errs) = req.validate() {
        return Err(ServerFnError::new(errs.join(", ")));
    }
    let pool = ssr_helpers::pool()?;

    let mut tx = pool.begin().await.map_err(|e| ServerFnError::new(e.to_string()))?;
    let id = ssr_helpers::insert_recipe_in_tx(&mut tx, &user.id, &req).await?;
    tx.commit().await.map_err(|e| ServerFnError::new(e.to_string()))?;

    ssr_helpers::load_recipe_detail(&pool, &id, Some(&user.id)).await
}

#[server(prefix = "/fn", input = Json)]
pub async fn create_recipes_batch_fn(
    recipes: Vec<CreateRecipeRequest>,
) -> Result<Vec<RecipeDetail>, ServerFnError> {
    use recetario_core::BatchCreateRecipesRequest;

    let user = ssr_helpers::require_user()?;
    let batch = BatchCreateRecipesRequest { recipes };
    if let Err(errs) = batch.validate() {
        return Err(ServerFnError::new(errs.join(", ")));
    }
    let pool = ssr_helpers::pool()?;

    let mut tx = pool.begin().await.map_err(|e| ServerFnError::new(e.to_string()))?;
    let mut created_ids = Vec::with_capacity(batch.recipes.len());
    for recipe in &batch.recipes {
        let id = ssr_helpers::insert_recipe_in_tx(&mut tx, &user.id, recipe).await?;
        created_ids.push(id);
    }
    tx.commit().await.map_err(|e| ServerFnError::new(e.to_string()))?;

    let mut details = Vec::with_capacity(created_ids.len());
    for id in &created_ids {
        details.push(ssr_helpers::load_recipe_detail(&pool, id, Some(&user.id)).await?);
    }
    Ok(details)
}

#[server(prefix = "/fn")]
pub async fn delete_recipe_fn(id: String) -> Result<(), ServerFnError> {
    let user = ssr_helpers::require_user()?;
    let pool = ssr_helpers::pool()?;

    let owner_id: String = sqlx::query_scalar("SELECT user_id FROM recipes WHERE id = ?")
        .bind(&id)
        .fetch_optional(&pool)
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?
        .ok_or_else(|| ServerFnError::new("Receta no encontrada"))?;

    if owner_id != user.id && !user.is_admin {
        return Err(ServerFnError::new("No tienes permisos para eliminar esta receta"));
    }

    sqlx::query("DELETE FROM recipes WHERE id = ?")
        .bind(&id)
        .execute(&pool)
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;
    Ok(())
}

#[server(prefix = "/fn")]
pub async fn create_share_link_fn(recipe_id: String) -> Result<ShareLinkResponse, ServerFnError> {
    use uuid::Uuid;

    let user = ssr_helpers::require_user()?;
    let pool = ssr_helpers::pool()?;

    let owner_id: String = sqlx::query_scalar("SELECT user_id FROM recipes WHERE id = ?")
        .bind(&recipe_id)
        .fetch_optional(&pool)
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?
        .ok_or_else(|| ServerFnError::new("Receta no encontrada"))?;

    if owner_id != user.id && !user.is_admin {
        return Err(ServerFnError::new("No tienes permisos para compartir esta receta"));
    }

    let existing: Option<String> =
        sqlx::query_scalar("SELECT share_token FROM recipes WHERE id = ?")
            .bind(&recipe_id)
            .fetch_one(&pool)
            .await
            .map_err(|e| ServerFnError::new(e.to_string()))?;

    let share_token = match existing {
        Some(t) if !t.is_empty() => t,
        _ => {
            let token = Uuid::new_v4().simple().to_string();
            sqlx::query("UPDATE recipes SET share_token = ? WHERE id = ?")
                .bind(&token)
                .bind(&recipe_id)
                .execute(&pool)
                .await
                .map_err(|e| ServerFnError::new(e.to_string()))?;
            token
        }
    };

    Ok(ShareLinkResponse {
        share_path: format!("/api/v1/shared/{share_token}"),
        share_token,
    })
}

#[server(prefix = "/fn")]
pub async fn list_collections_fn() -> Result<Vec<Collection>, ServerFnError> {
    use sqlx::Row;

    let user = ssr_helpers::require_user()?;
    let pool = ssr_helpers::pool()?;
    let rows = sqlx::query(
        "SELECT id, user_id, name, description, is_public, created_at, updated_at
         FROM collections WHERE user_id = ? ORDER BY created_at DESC",
    )
    .bind(&user.id)
    .fetch_all(&pool)
    .await
    .map_err(|e| ServerFnError::new(e.to_string()))?;

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        let id: String = row.try_get("id").map_err(|e| ServerFnError::new(e.to_string()))?;
        let recipe_ids = ssr_helpers::load_collection_recipe_ids(&pool, &id).await?;
        out.push(ssr_helpers::row_to_collection(&row, recipe_ids)?);
    }
    Ok(out)
}

#[server(prefix = "/fn")]
pub async fn get_collection_detail_fn(id: String) -> Result<CollectionDetail, ServerFnError> {
    use sqlx::Row;

    let viewer = ssr_helpers::optional_user();
    let viewer_id = viewer.as_ref().map(|u| u.id.as_str());
    let pool = ssr_helpers::pool()?;

    let collection = ssr_helpers::load_collection(&pool, &id).await?;
    let is_owner = viewer_id == Some(collection.user_id.as_str());
    if !collection.is_public && !is_owner {
        return Err(ServerFnError::new("Colección no encontrada"));
    }

    let rows = sqlx::query(
        "SELECT r.id, r.user_id, r.title, r.description, r.prep_time, r.cook_time, r.servings,
                r.difficulty, r.category, r.cuisine, r.image_url, r.created_at, r.updated_at
         FROM collection_recipes cr
         INNER JOIN recipes r ON r.id = cr.recipe_id
         WHERE cr.collection_id = ?
         ORDER BY r.created_at DESC",
    )
    .bind(&id)
    .fetch_all(&pool)
    .await
    .map_err(|e| ServerFnError::new(e.to_string()))?;

    let mut recipes = Vec::with_capacity(rows.len());
    for row in rows {
        let rid: String = row.try_get("id").map_err(|e| ServerFnError::new(e.to_string()))?;
        let tags = ssr_helpers::load_tags(&pool, &rid).await?;
        recipes.push(ssr_helpers::row_to_recipe_summary(&row, tags, viewer_id)?);
    }

    Ok(CollectionDetail {
        collection,
        is_owner,
        recipes,
    })
}

#[server(prefix = "/fn", input = Json)]
pub async fn create_collection_fn(req: CreateCollectionRequest) -> Result<Collection, ServerFnError> {
    use chrono::Utc;
    use uuid::Uuid;

    let user = ssr_helpers::require_user()?;
    if let Err(errs) = req.validate() {
        return Err(ServerFnError::new(errs.join(", ")));
    }
    let pool = ssr_helpers::pool()?;
    let id = Uuid::new_v4().to_string();
    let now = Utc::now();

    sqlx::query(
        "INSERT INTO collections (id, user_id, name, description, is_public, created_at, updated_at)
         VALUES (?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(&user.id)
    .bind(req.name.trim())
    .bind(req.description.trim())
    .bind(if req.is_public { 1_i64 } else { 0_i64 })
    .bind(now.to_rfc3339())
    .bind(now.to_rfc3339())
    .execute(&pool)
    .await
    .map_err(|e| ServerFnError::new(e.to_string()))?;

    Ok(Collection {
        id,
        user_id: user.id,
        name: req.name.trim().to_string(),
        description: req.description.trim().to_string(),
        is_public: req.is_public,
        recipe_ids: Vec::new(),
        created_at: now,
        updated_at: now,
    })
}

#[server(prefix = "/fn", input = Json)]
pub async fn update_collection_fn(
    id: String,
    req: UpdateCollectionRequest,
) -> Result<Collection, ServerFnError> {
    use chrono::Utc;

    let user = ssr_helpers::require_user()?;
    if let Err(errs) = req.validate() {
        return Err(ServerFnError::new(errs.join(", ")));
    }
    let pool = ssr_helpers::pool()?;
    ssr_helpers::ensure_owned_collection(&pool, &id, &user.id).await?;

    let now = Utc::now().to_rfc3339();
    sqlx::query(
        "UPDATE collections SET name = ?, description = ?, is_public = ?, updated_at = ? WHERE id = ?",
    )
    .bind(req.name.trim())
    .bind(req.description.trim())
    .bind(if req.is_public { 1_i64 } else { 0_i64 })
    .bind(&now)
    .bind(&id)
    .execute(&pool)
    .await
    .map_err(|e| ServerFnError::new(e.to_string()))?;

    ssr_helpers::load_collection(&pool, &id).await
}

#[server(prefix = "/fn")]
pub async fn delete_collection_fn(id: String) -> Result<(), ServerFnError> {
    let user = ssr_helpers::require_user()?;
    let pool = ssr_helpers::pool()?;
    ssr_helpers::ensure_owned_collection(&pool, &id, &user.id).await?;

    sqlx::query("DELETE FROM collections WHERE id = ?")
        .bind(&id)
        .execute(&pool)
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;
    Ok(())
}

#[server(prefix = "/fn")]
pub async fn add_recipe_to_collection_fn(
    collection_id: String,
    recipe_id: String,
) -> Result<(), ServerFnError> {
    let user = ssr_helpers::require_user()?;
    let recipe_id = recipe_id.trim().to_string();
    if recipe_id.is_empty() {
        return Err(ServerFnError::new("Selecciona una receta"));
    }
    let pool = ssr_helpers::pool()?;
    ssr_helpers::ensure_owned_collection(&pool, &collection_id, &user.id).await?;

    let exists: Option<i64> = sqlx::query_scalar("SELECT 1 FROM recipes WHERE id = ?")
        .bind(&recipe_id)
        .fetch_optional(&pool)
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;
    if exists.is_none() {
        return Err(ServerFnError::new("Receta no encontrada"));
    }

    sqlx::query(
        "INSERT OR IGNORE INTO collection_recipes (collection_id, recipe_id) VALUES (?, ?)",
    )
    .bind(&collection_id)
    .bind(&recipe_id)
    .execute(&pool)
    .await
    .map_err(|e| ServerFnError::new(e.to_string()))?;
    Ok(())
}

#[server(prefix = "/fn")]
pub async fn remove_recipe_from_collection_fn(
    collection_id: String,
    recipe_id: String,
) -> Result<(), ServerFnError> {
    let user = ssr_helpers::require_user()?;
    let pool = ssr_helpers::pool()?;
    ssr_helpers::ensure_owned_collection(&pool, &collection_id, &user.id).await?;

    sqlx::query("DELETE FROM collection_recipes WHERE collection_id = ? AND recipe_id = ?")
        .bind(&collection_id)
        .bind(recipe_id.trim())
        .execute(&pool)
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;
    Ok(())
}

#[server(prefix = "/fn")]
pub async fn list_shopping_items_fn() -> Result<Vec<ShoppingListItem>, ServerFnError> {
    let user = ssr_helpers::require_user()?;
    let pool = ssr_helpers::pool()?;
    let rows = sqlx::query(
        "SELECT id, user_id, recipe_id, name, quantity, unit, amount_text, checked, position, created_at
         FROM shopping_list_items WHERE user_id = ?
         ORDER BY checked ASC, position ASC, created_at ASC",
    )
    .bind(&user.id)
    .fetch_all(&pool)
    .await
    .map_err(|e| ServerFnError::new(e.to_string()))?;

    let mut out = Vec::with_capacity(rows.len());
    for row in rows {
        out.push(ssr_helpers::row_to_shopping_item(&row)?);
    }
    Ok(out)
}

#[server(prefix = "/fn", input = Json)]
pub async fn add_shopping_item_fn(
    req: AddShoppingItemRequest,
) -> Result<ShoppingListItem, ServerFnError> {
    use chrono::Utc;
    use uuid::Uuid;

    let user = ssr_helpers::require_user()?;
    if req.name.trim().is_empty() {
        return Err(ServerFnError::new("El nombre del producto es obligatorio"));
    }
    let pool = ssr_helpers::pool()?;
    let next_pos: i32 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(position), 0) + 1 FROM shopping_list_items WHERE user_id = ?",
    )
    .bind(&user.id)
    .fetch_one(&pool)
    .await
    .map_err(|e| ServerFnError::new(e.to_string()))?;

    let id = Uuid::new_v4().to_string();
    let now = Utc::now();
    sqlx::query(
        "INSERT INTO shopping_list_items (id, user_id, recipe_id, name, quantity, unit, amount_text, checked, position, created_at)
         VALUES (?, ?, NULL, ?, ?, ?, ?, 0, ?, ?)",
    )
    .bind(&id)
    .bind(&user.id)
    .bind(req.name.trim())
    .bind(req.quantity)
    .bind(req.unit.trim())
    .bind(req.amount_text.trim())
    .bind(next_pos)
    .bind(now.to_rfc3339())
    .execute(&pool)
    .await
    .map_err(|e| ServerFnError::new(e.to_string()))?;

    Ok(ShoppingListItem {
        id,
        user_id: user.id,
        recipe_id: None,
        name: req.name.trim().to_string(),
        quantity: req.quantity,
        unit: req.unit.trim().to_string(),
        amount_text: req.amount_text.trim().to_string(),
        checked: false,
        position: next_pos,
        created_at: now,
    })
}

#[server(prefix = "/fn", input = Json)]
pub async fn add_recipe_to_shopping_list_fn(
    recipe_id: String,
    ingredient_names: Vec<String>,
) -> Result<Vec<ShoppingListItem>, ServerFnError> {
    use chrono::Utc;
    use std::collections::HashSet;
    use uuid::Uuid;

    let user = ssr_helpers::require_user()?;
    let pool = ssr_helpers::pool()?;

    let exists: Option<i64> = sqlx::query_scalar("SELECT 1 FROM recipes WHERE id = ?")
        .bind(&recipe_id)
        .fetch_optional(&pool)
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;
    if exists.is_none() {
        return Err(ServerFnError::new("Receta no encontrada"));
    }

    let existing_rows: Vec<String> = sqlx::query_scalar(
        "SELECT name FROM shopping_list_items WHERE user_id = ? AND checked = 0",
    )
    .bind(&user.id)
    .fetch_all(&pool)
    .await
    .map_err(|e| ServerFnError::new(e.to_string()))?;

    let mut existing: HashSet<String> = existing_rows
        .into_iter()
        .map(|s| s.trim().to_lowercase())
        .collect();

    let mut next_pos: i32 = sqlx::query_scalar(
        "SELECT COALESCE(MAX(position), 0) + 1 FROM shopping_list_items WHERE user_id = ?",
    )
    .bind(&user.id)
    .fetch_one(&pool)
    .await
    .map_err(|e| ServerFnError::new(e.to_string()))?;

    let now = Utc::now();
    let mut tx = pool.begin().await.map_err(|e| ServerFnError::new(e.to_string()))?;
    let mut created = Vec::new();

    for raw_name in ingredient_names {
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
        .bind(&user.id)
        .bind(&recipe_id)
        .bind(&name)
        .bind(next_pos)
        .bind(now.to_rfc3339())
        .execute(&mut *tx)
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;

        created.push(ShoppingListItem {
            id: item_id,
            user_id: user.id.clone(),
            recipe_id: Some(recipe_id.clone()),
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

    tx.commit().await.map_err(|e| ServerFnError::new(e.to_string()))?;
    Ok(created)
}

#[server(prefix = "/fn")]
pub async fn toggle_shopping_item_fn(
    id: String,
    checked: bool,
) -> Result<ShoppingListItem, ServerFnError> {
    let user = ssr_helpers::require_user()?;
    let pool = ssr_helpers::pool()?;

    let res = sqlx::query(
        "UPDATE shopping_list_items SET checked = ? WHERE id = ? AND user_id = ?",
    )
    .bind(if checked { 1_i64 } else { 0_i64 })
    .bind(&id)
    .bind(&user.id)
    .execute(&pool)
    .await
    .map_err(|e| ServerFnError::new(e.to_string()))?;

    if res.rows_affected() == 0 {
        return Err(ServerFnError::new("Producto no encontrado"));
    }

    let row = sqlx::query(
        "SELECT id, user_id, recipe_id, name, quantity, unit, amount_text, checked, position, created_at
         FROM shopping_list_items WHERE id = ?",
    )
    .bind(&id)
    .fetch_one(&pool)
    .await
    .map_err(|e| ServerFnError::new(e.to_string()))?;

    ssr_helpers::row_to_shopping_item(&row)
}

#[server(prefix = "/fn")]
pub async fn clear_checked_shopping_items_fn() -> Result<(), ServerFnError> {
    let user = ssr_helpers::require_user()?;
    let pool = ssr_helpers::pool()?;

    sqlx::query("DELETE FROM shopping_list_items WHERE user_id = ? AND checked = 1")
        .bind(&user.id)
        .execute(&pool)
        .await
        .map_err(|e| ServerFnError::new(e.to_string()))?;
    Ok(())
}
