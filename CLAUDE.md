# CLAUDE.md

This file provides guidance to AI coding assistants working in this repository.

## Project

Multi-platform recipe management app:
- **Rust workspace (`crates/`):**
  - `recetario-core` (`crates/core`): shared domain models, `/api/v1` DTOs, validation rules (must compile for both native and `wasm32-unknown-unknown` — do not add `tokio`, `sqlx`, or OS-only crates here).
  - `recetario-client` (`crates/client`): typed `reqwest` API client for desktop/CLI consumers.
  - `recetario-web` (`crates/web`): Leptos 0.8 SSR/hydrate web frontend.
  - `recetario-server` (`crates/server`): Axum 0.8 + SQLx SQLite API server (`/api/v1/*`) + Leptos SSR host + WebP uploads + Ollama OCR.
  - `recetario-desktop` (`crates/desktop`): native Rust desktop app built with GPUI 0.3 (Spanish UI + local offline cache).
- **Android (`mobile/`):** native Kotlin + Jetpack Compose multi-module Gradle app (`app`, `data`, `domain`, `network`, Room offline cache, Spanish UI).

## Commands

```bash
cargo run -p recetario-server
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo check -p recetario-web --target wasm32-unknown-unknown --features hydrate
```

## Architecture & Conventions

- **Database:** SQLite via `sqlx` (`WAL` mode, `foreign_keys = ON`, `busy_timeout = 5s`) with migrations in `crates/server/migrations/`. All queries use `?` parameter bindings.
- **Auth:** Argon2id password hashing + HS256 JWT (`jsonwebtoken`, explicit `Algorithm::HS256` validation) + hashed, rotating `refresh_tokens` in SQLite.
- **Error format:** `AppError` serializes `ApiErrorBody { code, message, details }`.
- **Ownership:** Resource ownership always comes from `AuthUser` (`claims.sub`), never from request payloads.
