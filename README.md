# Recetario

A cross-platform recipe management application with a Rust backend (Axum + SQLx SQLite), Leptos web UI, typed Rust client crate, and native Kotlin/Jetpack Compose Android client.

## Project Structure

```text
recetario/
├── Cargo.toml             # Rust workspace
├── crates/
│   ├── core/              # Shared domain models, v1 API DTOs, validation (native + wasm32)
│   ├── client/            # Typed async HTTP client (for GPUI desktop / CLI)
│   ├── web/               # Leptos 0.8 SSR/hydrate web UI (Spanish)
│   ├── server/            # Axum 0.8 + SQLx SQLite REST API (/api/v1) + Leptos SSR + Ollama OCR
│   └── desktop/           # Native desktop app in Rust (GPUI, Spanish, offline cache)
└── mobile/                # Native Android client (Kotlin + Jetpack Compose + Room, Spanish)
```

## Quick Start

```bash
cargo run -p recetario-server
```

The server starts on `:8080` with:
- Leptos web UI at `/`
- Versioned JSON API at `/api/v1/*`
- Health check at `/healthz`

SQLite (`recetario.db` by default) is created and migrated automatically on startup (`crates/server/migrations/0001_initial.sql`).

## Checks & Linting

```bash
cargo check
cargo clippy --all-targets -- -D warnings
cargo check -p recetario-web --target wasm32-unknown-unknown --features hydrate
cargo run -p recetario-desktop   # requires libfontconfig1-dev, libfreetype-dev, libxkbcommon-dev on Linux
```
