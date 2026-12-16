# Running Recetario with Docker

## Quick start

```bash
cp .env.example .env
# edit .env and set JWT_SECRET (openssl rand -base64 32)
docker compose up --build
```

The server is then reachable at `http://localhost:8080`:
- Leptos SSR/hydrate web UI at `/`
- Versioned JSON API at `/api/v1/*`
- Health check at `/healthz`

## What the image contains

The root `Dockerfile` is a two-stage build:

1. **Build stage** (`rust:1.90-bookworm`) — compiles the release binary with `cargo build --release -p recetario-server`.
2. **Runtime stage** (`gcr.io/distroless/cc-debian12:nonroot`) — contains only the compiled `recetario-server` binary (with embedded SQLx migrations and static assets), running as the built-in unprivileged `nonroot` user (`nonroot:nonroot`). No shell or package manager is included.

## Persistence

Two runtime directories need to survive container restarts/recreates:

- The SQLite database (`DATABASE_URL`, set to `sqlite:///app/data/recetario.db` in the container)
- Uploaded recipe images & handwritten OCR scans (`UPLOAD_DIR`, set to `/app/uploads` in `docker-compose.yml`)

`docker-compose.yml` mounts both as named volumes (`recetario-db`, `recetario-uploads`) so `docker compose down` (without `-v`) preserves them. `docker compose down -v` deletes both — same caution as `make db-reset` in local development.

## Configuration

All environment variables are read in `crates/server/src/main.rs`; `docker-compose.yml` overrides defaults for container paths and host Ollama access:

| Env var | Compose default | Bare `cargo run` fallback | Purpose |
|---|---|---|---|
| `JWT_SECRET` | **required**, no default (compose fails fast if unset) | `dev-secret-change-in-production` | Signs/verifies HS256 JWTs |
| `DATABASE_URL` | `sqlite:///app/data/recetario.db` | `sqlite://recetario.db` | SQLite connection string |
| `UPLOAD_DIR` | `/app/uploads` | `./uploads` | WebP image & OCR scan storage |
| `OLLAMA_URL` | `http://host.docker.internal:11434` (via `extra_hosts`) | `http://localhost:11434` | Local Ollama instance for handwritten recipe OCR |
| `OLLAMA_VISION_MODEL` | `qwen2.5vl` | `qwen2.5vl` | Vision model used by Ollama OCR |
| `PORT` | `8080` | `8080` | HTTP listen port |

`docker-compose.yml` deliberately does **not** default `JWT_SECRET` — running with the bare-metal dev fallback secret in a container is a worse failure mode than refusing to start.

## Known limitations

- **No `HEALTHCHECK`.** Distroless has no shell or `curl`/`wget` to run one from inside the container. Probe `GET /healthz` from outside the container (see [`RELEASE_AND_OBSERVABILITY.md`](RELEASE_AND_OBSERVABILITY.md)).
- **Single container, no reverse proxy/TLS.** Fine for local use or behind an existing ingress/reverse proxy; `docker-compose.yml` doesn't attempt to add either.

## Building the image standalone (without compose)

```bash
docker build -t recetario:local .
docker run -p 8080:8080 \
  -e JWT_SECRET="$(openssl rand -base64 32)" \
  -e DATABASE_URL=sqlite:///app/data/recetario.db \
  -e UPLOAD_DIR=/app/uploads \
  -v recetario-db:/app/data \
  -v recetario-uploads:/app/uploads \
  recetario:local
```
