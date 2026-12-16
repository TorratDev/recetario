# Copilot Instructions

Global engineering principles for **Recetario**. See [`CLAUDE.md`](../CLAUDE.md) and [`docs/ARCHITECTURE.md`](../docs/ARCHITECTURE.md) for the full workspace overview.

## Engineering Principles

- **Senior-level critical thinking**: Propose the best solution, not the easiest. Identify coupling, unnecessary allocations, fragile assumptions, and technical debt before presenting a change.
- **Simplicity first**: Prefer simple, explicit code over clever abstractions. Optimize for readability first, performance second.
- **Minimal, focused changes**: Make well-scoped changes that address the specific requirement. Do not refactor unrelated code in the same change.
- **Spec adherence**: Follow written requirements exactly. When something is ambiguous, ask before assuming.
- **Mirror the codebase**: Match the structure, naming, and patterns of existing code. Do not introduce new patterns or dependencies unless the existing code has none to follow.

## Project Context

- **Rust workspace (`crates/`)**:
  - `recetario-core` (`crates/core`): shared domain models, `/api/v1` DTOs, validation rules (must compile for both native and `wasm32-unknown-unknown` — never add `tokio`, `sqlx`, or OS-only crates here).
  - `recetario-client` (`crates/client`): typed `reqwest` API client for desktop/CLI consumers.
  - `recetario-web` (`crates/web`): Leptos 0.8 SSR/hydrate web frontend (Spanish UI).
  - `recetario-server` (`crates/server`): Axum 0.8 + SQLx SQLite API server (`/api/v1/*`) + Leptos SSR host + WebP uploads + local Ollama OCR.
  - `recetario-desktop` (`crates/desktop`): native Rust desktop app built with GPUI (Spanish UI + local offline cache).
- **Android (`mobile/`)**: native Kotlin + Jetpack Compose multi-module Gradle app (`app`, `data`, `domain`, `network`, Room offline cache, Spanish UI).

## Architecture & Conventions

- **Database**: SQLite via `sqlx` (`WAL` mode, `foreign_keys = ON`, `busy_timeout = 5s`) with migrations in `crates/server/migrations/`. All queries use `?` parameter bindings.
- **Auth**: Argon2id password hashing + HS256 JWT (`jsonwebtoken`, explicit `Algorithm::HS256` validation) + hashed, rotating `refresh_tokens` in SQLite.
- **Error format**: `AppError` serializes `ApiErrorBody { code, message, details }`.
- **Ownership**: Resource ownership always comes from `AuthUser` (`claims.sub`), never from request payloads.

## Verification Commands

```bash
cargo check --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo check -p recetario-web --target wasm32-unknown-unknown --features hydrate
```
