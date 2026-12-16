# API Changelog

Tracks changes to the `/api/v1` contract defined in `crates/core` and `crates/server/src/lib.rs`. See [`VERSIONING.md`](VERSIONING.md) for what counts as breaking vs. additive.

## 1.0.0 — Rust `/api/v1` contract

- Versioned JSON API mounted at `/api/v1` with unified `ApiErrorBody { code, message, details }` error responses.
- Endpoints:
  - **Auth:** `POST /api/v1/auth/{register,login,refresh,logout}`
  - **Users:** `GET, PUT /api/v1/users/me`
  - **Recipes:** `GET, POST /api/v1/recipes`, `GET, PUT, DELETE /api/v1/recipes/{id}`, `POST /api/v1/recipes/ocr`
  - **Sharing:** `POST, DELETE /api/v1/recipes/{id}/share`, `GET /api/v1/shared/{token}`
  - **Collections:** `GET, POST /api/v1/collections`, `GET, PUT, DELETE /api/v1/collections/{id}`, `POST /api/v1/collections/{id}/recipes`, `DELETE /api/v1/collections/{id}/recipes/{recipe_id}`
  - **Shopping list:** `GET /api/v1/shopping-list`, `POST /api/v1/shopping-list/items`, `PATCH, DELETE /api/v1/shopping-list/items/{id}`, `POST /api/v1/shopping-list/from-recipe`, `DELETE /api/v1/shopping-list/checked`
  - **Uploads:** `POST /api/v1/uploads`, `DELETE /api/v1/uploads/{id}` (plus public `GET /uploads/{id}` and `GET /healthz`)
