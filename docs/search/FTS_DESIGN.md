# Search & Indexing Design

Status: proposed, not yet implemented.

## Current implementation

`push_filters` in `crates/server/src/routes/recipes.rs` builds a parameterized SQLx `QueryBuilder` `WHERE` clause and matches `title`, `description`, and `ingredients.name` with `LIKE '%term%'` (leading wildcard, so no B-tree index can serve the text match — every search query scans `recipes` and runs a correlated `EXISTS (SELECT 1 FROM ingredients i WHERE i.recipe_id = recipes.id AND i.name LIKE ?)` subquery).

`crates/server/migrations/0001_initial.sql` already defines B-tree indexes for the relational lookups (`idx_recipes_user_id`, `idx_recipes_difficulty`, `idx_ingredients_recipe_id`, `idx_instructions_recipe_id`, `idx_recipe_tags_tag`, `idx_collections_user_id`, `idx_collection_recipes_recipe_id`, `idx_refresh_tokens_user_id`, `idx_shopping_list_items_user_id`).

At household scale (dozens to hundreds of recipes) `LIKE` is fast enough, but full-text search with ranking and stemming requires FTS5.

## Why not `EXTERNAL CONTENT` FTS5

SQLite FTS5's `content=` external-content mode ties each FTS row to the source table's `rowid`. Every table in `0001_initial.sql` uses a `TEXT PRIMARY KEY` (UUID strings) — `recipes.id`, `ingredients.id`, etc. — so there is no stable integer `rowid` to key against without adding a shadow integer column or using `WITHOUT ROWID` (which FTS5 does not support as a content table).

## Proposed approach: standalone FTS5 table, `id` as a regular column

Use a **standalone** FTS5 table that stores the UUID as an ordinary `UNINDEXED` column instead of relying on `rowid` mapping:

```sql
CREATE VIRTUAL TABLE IF NOT EXISTS recipe_search USING fts5(
    id UNINDEXED,
    title,
    description,
    ingredients_text,
    tokenize = 'porter unicode61'
);
```

FTS5 still allocates its own internal integer `rowid` for this table; the app never touches it and always joins on `id`:

```sql
SELECT r.id, r.title, ...
FROM recipes r
JOIN recipe_search s ON s.id = r.id
WHERE recipe_search MATCH ?
ORDER BY bm25(recipe_search)
LIMIT ? OFFSET ?;
```

### Keeping it in sync

Standalone FTS5 tables don't auto-sync — writes must keep `recipe_search` updated:

1. **Triggers** on `recipes` and `ingredients` (`AFTER INSERT/UPDATE/DELETE`) that `DELETE FROM recipe_search WHERE id = ...` then re-`INSERT` a recomputed row (`ingredients_text` is an aggregate of all of a recipe's ingredient names, so any ingredient change recomputes the row).
2. **Application-level sync** inside `create_recipe` / `update_recipe` / `delete_recipe` in `crates/server/src/routes/recipes.rs` within the same SQLx transaction.

**Triggers** are recommended because they cannot be bypassed by future write paths or direct SQL scripts.

### Query-time concerns

- **Sanitize user input before `MATCH`.** FTS5 query syntax treats `-`, `"`, `*`, `AND`/`OR`/`NOT`, etc. as operators. Wrap each whitespace-split term in double quotes (escaping internal `"`) and join with `AND`/`OR` — never pass raw user input directly to `MATCH`.
- **Ranking**: order by `bm25(recipe_search)` (ascending — lower is more relevant), optionally weighted per-column (`bm25(recipe_search, 3.0, 1.0, 1.0)` to weight title above description and ingredients).

## Additional non-FTS indexes to consider

`0001_initial.sql` already indexes `difficulty` and `ingredients(recipe_id)`. If filtering/sorting volume grows, add:

```sql
CREATE INDEX IF NOT EXISTS idx_recipes_category   ON recipes(category);
CREATE INDEX IF NOT EXISTS idx_recipes_cuisine    ON recipes(cuisine);
CREATE INDEX IF NOT EXISTS idx_recipes_created_at ON recipes(created_at);
CREATE INDEX IF NOT EXISTS idx_recipes_title      ON recipes(title);
```

## Migration plan (`0002_fts5_search.sql`)

1. Add `recipe_search`, sync triggers, and any extra non-FTS indexes in a new SQLx migration (`crates/server/migrations/0002_fts5_search.sql`).
2. Backfill existing recipes inside the migration:
   ```sql
   INSERT INTO recipe_search (id, title, description, ingredients_text)
   SELECT id, title, description,
          COALESCE((SELECT group_concat(name, ' ') FROM ingredients WHERE recipe_id = recipes.id), '')
   FROM recipes;
   ```
3. Update `push_filters` in `crates/server/src/routes/recipes.rs` to join `recipe_search` with `MATCH` when `q.q` is non-empty, keeping all other filter clauses (`difficulty`, `max_cook_time`, `category`, `cuisine`, `tag`) as-is.
