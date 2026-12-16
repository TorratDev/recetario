#!/bin/bash
set -euo pipefail

echo "Recetario Quick Start (Rust + Leptos + SQLite)"
echo "=============================================="

wasm-pack build --target web --out-dir ../../target/site/pkg --out-name recetario-web crates/web -- --no-default-features --features hydrate
cp target/site/pkg/recetario-web_bg.wasm target/site/pkg/recetario-web.wasm

cargo run -p recetario-server
