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

Three runtime directories/volumes need to survive container restarts/recreates:

- The SQLite database (`DATABASE_URL`, set to `sqlite:///app/data/recetario.db` in the container)
- Uploaded recipe images & handwritten OCR scans (`UPLOAD_DIR`, set to `/app/uploads` in `docker-compose.yml`)
- Downloaded Ollama vision models (`/root/.ollama` in the `ollama` service)

`docker-compose.yml` mounts all three as named volumes (`recetario-db`, `recetario-uploads`, `recetario-ollama`) so `docker compose down` (without `-v`) preserves them. `docker compose down -v` deletes all three — same caution as `make db-reset` in local development.

## Configuration

All environment variables are read in `crates/server/src/main.rs`; `docker-compose.yml` bundles `ollama` and `ollama-init` (which automatically pulls `OLLAMA_VISION_MODEL` on startup) and configures `api` to talk to `http://ollama:11434`:

| Env var | Compose default | Bare `cargo run` fallback | Purpose |
|---|---|---|---|
| `JWT_SECRET` | **required**, no default (compose fails fast if unset) | `dev-secret-change-in-production` | Signs/verifies HS256 JWTs |
| `DATABASE_URL` | `sqlite:///app/data/recetario.db` | `sqlite://recetario.db` | SQLite connection string |
| `UPLOAD_DIR` | `/app/uploads` | `./uploads` | WebP image & OCR scan storage |
| `OLLAMA_URL` | `http://ollama:11434` (bundled `ollama` service) | `http://localhost:11434` | Ollama instance for handwritten recipe OCR |
| `OLLAMA_VISION_MODEL` | `qwen2.5vl` | `qwen2.5vl` | Vision model used by Ollama OCR |
| `OLLAMA_AUTO_START` | `"false"` (managed by Compose `ollama` service) | `true` | Auto-start local `ollama serve` when `OLLAMA_URL` is localhost |
| `OLLAMA_AUTO_PULL` | `true` | `true` | Auto-pull `OLLAMA_VISION_MODEL` if missing from Ollama |
| `PORT` | `8080` | `8080` | HTTP listen port |

`docker-compose.yml` deliberately does **not** default `JWT_SECRET` — running with the bare-metal dev fallback secret in a container is a worse failure mode than refusing to start.

## Known limitations

- **No `HEALTHCHECK` on `api`.** Distroless has no shell or `curl`/`wget` to run one from inside the container. Probe `GET /healthz` from outside the container (see [`RELEASE_AND_OBSERVABILITY.md`](RELEASE_AND_OBSERVABILITY.md)).
- **No reverse proxy/TLS.** Fine for local use or behind an existing ingress/reverse proxy; `docker-compose.yml` doesn't attempt to add either.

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
