.PHONY: help build check run desktop-run desktop-check lint wasm-check db-reset

help:
	@echo "Recetario Development Commands"
	@echo "=============================="
	@echo "  make run           - Run the Rust Axum + Leptos server"
	@echo "  make desktop-run   - Run the native GPUI desktop app"
	@echo "  make desktop-check - Type-check the GPUI desktop crate"
	@echo "  make check         - Type-check the default workspace"
	@echo "  make build         - Build the default workspace"
	@echo "  make lint          - Run clippy with -D warnings"
	@echo "  make wasm-check    - Check recetario-web compiles for wasm32"
	@echo "  make db-reset      - Delete local recetario.db"

check:
	cargo check

build:
	cargo build

run:
	cargo run -p recetario-server

desktop-run:
	cargo run -p recetario-desktop

desktop-check:
	cargo check -p recetario-desktop

lint:
	cargo clippy --all-targets -- -D warnings

wasm-check:
	cargo check -p recetario-web --target wasm32-unknown-unknown --features hydrate

db-reset:
	rm -f recetario.db recetario.db-shm recetario.db-wal
