# Release Process & Observability

## Release process

### Trigger

`.github/workflows/release.yml` runs `cargo check --workspace` and builds/pushes the root `Dockerfile` to `ghcr.io/<owner>/<repo>` whenever a tag matching `v*.*.*` (e.g. `v1.2.0`) is pushed. This is separate from `.github/workflows/rust.yml`, which runs `cargo check --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, and `cargo check -p recetario-web --target wasm32-unknown-unknown --features hydrate` on every push/PR to `main`.

### Cutting a release

```bash
git checkout main && git pull
git tag v1.2.0
git push origin v1.2.0
```

The workflow logs into GHCR with `GITHUB_TOKEN`, builds the image with Buildx, and pushes three tags: the exact version (`v1.2.0`), the `major.minor` floating tag (`v1.2`), and `latest`.

Versioning follows semver against the **API contract** described in [`../api/VERSIONING.md`](../api/VERSIONING.md) — a breaking API change is a major bump, regardless of how small the code diff is; an additive API change or backend-only fix is minor/patch. [`../api/CHANGELOG.md`](../api/CHANGELOG.md) should be updated before tagging.

### Rollback

Every previous tag's image remains in GHCR. Rolling back means re-deploying the prior tag's image — this repo doesn't prescribe a specific orchestrator, so the exact rollback command depends on where the image is run. Note that SQLx migrations in `crates/server/migrations/` are additive/forward-only (no automatic down migrations), so schema changes should remain backward-compatible across adjacent releases.

### What's deliberately not here yet

- No CD (automatic deploy after a successful release build) — publishing the image is as far as this pipeline goes.
- No image vulnerability scanning step (e.g. `docker/scout-action` or `anchore/scan-action`).

## Observability

### What exists today

- **Structured/tracing logs**: `crates/server/src/main.rs` initializes `tracing_subscriber` with `EnvFilter` (controlled via `RUST_LOG`, defaulting to `recetario_server=info,tower_http=info`), and `crates/server/src/lib.rs` attaches `tower_http::trace::TraceLayer::new_for_http()` to the Axum router.
- **`GET /healthz`**: `crates/server/src/routes/health.rs` runs `SELECT 1` against the SQLite pool and returns `200 {"status":"ok"}` when healthy (or an `AppError` JSON response on database failure). Intended for external container/orchestrator liveness and readiness probes, since the distroless runtime image has no shell or `curl`/`wget` for an internal `HEALTHCHECK` (see [`DOCKER.md`](DOCKER.md)).
- **Graceful shutdown**: `shutdown_signal()` in `crates/server/src/main.rs` handles `SIGINT` and `SIGTERM` for clean Axum server drainage.

### What's missing (future work, not implemented here)

- **Metrics**: No Prometheus `/metrics` endpoint or request latency/error-rate histograms yet.
- **Request-ID propagation**: No correlation/request-ID middleware attaching an ID to every log span and response header yet.
- **Distributed tracing**: Not applicable yet at single-service scale.
- **Alerting**: No alerting pipeline (Prometheus Alertmanager, Grafana alerts, etc.).
- **Log aggregation/shipping**: Logs go to stdout (12-factor container standard), with no external log shipping configured in `docker-compose.yml`.
