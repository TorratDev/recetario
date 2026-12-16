# Arquitectura y Visión de Recetario

Recetario es una aplicación **autoalojada (self-hosted)** para gestión de recetas del hogar, diseñada alrededor de un único núcleo en **Rust** con tres clientes nativos/web en **español**.

---

## 1. Principios de producto y hogar

- **Uso doméstico / familiar:** Pensada para un usuario o pequeña familia. El **primer usuario registrado** obtiene el rol de administrador (`is_admin = true`).
- **Cocina compartida:** Todos los miembros autenticados del hogar pueden consultar todas las recetas. Solo el autor de la receta o un administrador puede editarla o eliminarla.
- **Compartición externa opcional:** Cualquier receta puede generar un enlace público de solo lectura (`share_token`) accesible sin autenticación en `/api/v1/shared/{token}`.
- **Idioma:** Toda la interfaz (Web, Escritorio, Android) está en **español**. El reconocimiento OCR de recetas manuscritas soporta **español e inglés**.

---

## 2. Arquitectura técnica (Cargo Workspace + Android)

```text
recetario/
├── Cargo.toml                  # Workspace Rust
├── crates/
│   ├── core/                   # Modelos de dominio, DTOs /api/v1, validación (native + wasm32)
│   ├── client/                 # Cliente HTTP tipado (usado por GPUI Desktop y CLI)
│   ├── web/                    # UI Web en Leptos 0.8 (SSR + Hydration, #[server] functions)
│   ├── server/                 # Servidor Axum 0.8 + SQLx SQLite + Upload WebP + Ollama OCR
│   └── desktop/                # App de escritorio nativa en Rust con GPUI (español, caché offline)
└── mobile/                     # App Android nativa (Kotlin + Jetpack Compose + Room cache)
```

### Persistencia y multimedia
- **SQLite (`sqlx`):** Modo `WAL`, `foreign_keys = ON`, `busy_timeout = 5s`, migraciones embebidas en `crates/server/migrations/`.
- **Autenticación:** Argon2id para contraseñas, JWT HS256 con validación explícita de algoritmo (`Algorithm::HS256`) y `refresh_tokens` rotatorios con hash SHA-256 en SQLite.
- **Imágenes (`UPLOAD_DIR`):** Validación estricta por *magic bytes* (`image::guess_format`), redimensionado automático (ancho máximo 1600px) y conversión a **WebP**, con registro de propiedad en la tabla `uploads`.

### Reconocimiento de recetas manuscritas (OCR 100% local)
- Endpoint `POST /api/v1/recipes/ocr` (requiere autenticación).
- Guarda la foto original optimizada en `uploads` y la envía en Base64 a una instancia local de **Ollama** (`OLLAMA_URL`, `OLLAMA_VISION_MODEL`), sin llamadas a APIs externas en la nube.
- Devuelve un borrador estructurado (`CreateRecipeRequest`) + `source_scan_upload_id` para que el usuario revise y edite antes de guardar la receta definitiva.

### Estrategia offline (Android y Escritorio)
- **Online-first con caché local:** Los clientes consumen `/api/v1` y mantienen caché local (Room en Android, almacenamiento local en Desktop) para consultar recetas y marcar elementos de la lista de la compra sin conexión en la cocina o el supermercado.

---

## 3. Hoja de ruta (4 Hitos)

1. **Hito 1 — Backend Rust v1:** Esquema SQLite (`is_admin`, `share_token`, `ingredients.quantity`, `shopping_list_items`, `uploads`), endpoints `/api/v1`, subida WebP y OCR local con Ollama.
2. **Hito 2 — Web UI en Leptos (español):** SSR + Hydration con `#[server]` functions, catálogo, detalle con escalado de raciones y modo cocina, lista de la compra y escáner OCR.
3. **Hito 3 — Android Jetpack Compose (español):** Actualización a `/api/v1`, caché offline con Room, cámara para OCR manuscrito y lista de la compra.
4. **Hito 4 — Escritorio nativo con GPUI:** Cliente `crates/desktop` reutilizando `recetario-core` y `recetario-client`.
