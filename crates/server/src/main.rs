use recetario_server::{build_router, db, default_leptos_options, AppState};
use std::net::SocketAddr;
use std::path::PathBuf;
use tokio::net::TcpListener;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::registry()
        .with(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "recetario_server=info,tower_http=info".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let database_url =
        std::env::var("DATABASE_URL").unwrap_or_else(|_| "sqlite://recetario.db".to_string());
    let jwt_secret = match std::env::var("JWT_SECRET") {
        Ok(val) if !val.trim().is_empty() => val,
        _ => {
            tracing::warn!(
                "JWT_SECRET is not set; using insecure development default — do NOT use in production"
            );
            "dev-secret-change-in-production".to_string()
        }
    };
    let upload_dir = PathBuf::from(
        std::env::var("UPLOAD_DIR").unwrap_or_else(|_| "./uploads".to_string()),
    );
    let ollama_url = std::env::var("OLLAMA_URL")
        .unwrap_or_else(|_| "http://localhost:11434".to_string());
    let ollama_vision_model = std::env::var("OLLAMA_VISION_MODEL")
        .unwrap_or_else(|_| "qwen2.5vl".to_string());
    let ollama_auto_start = parse_env_bool("OLLAMA_AUTO_START", true);
    let ollama_auto_pull = parse_env_bool("OLLAMA_AUTO_PULL", true);
    let ollama_warmup = parse_env_bool("OLLAMA_WARMUP", true);
    let ollama_keep_alive = std::env::var("OLLAMA_KEEP_ALIVE")
        .ok()
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| "15m".to_string());
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8080);

    let pool = db::create_pool(&database_url).await?;
    let leptos_options = default_leptos_options();
    let wasm_js_path = PathBuf::from(leptos_options.site_root.as_ref())
        .join(leptos_options.site_pkg_dir.as_ref())
        .join(format!("{}.js", leptos_options.output_name));
    if !wasm_js_path.exists() {
        tracing::warn!(
            path = %wasm_js_path.display(),
            "WASM bundle not found; client hydration is disabled (auth forms will still work via HTML POST). Run `make wasm-build` or `make run` to build WASM."
        );
    }
    let state = AppState::new(
        pool,
        jwt_secret,
        leptos_options,
        upload_dir,
        ollama_url,
        ollama_vision_model,
    )
    .with_ollama_management(ollama_auto_start, ollama_auto_pull, ollama_keep_alive);
    let ollama_manager = state.ollama.clone();
    let app = build_router(state);

    if ollama_warmup {
        let warmup_ollama = ollama_manager.clone();
        tokio::spawn(async move {
            if let Err(err) = warmup_ollama.warmup().await {
                tracing::warn!(error = ?err, "Background Ollama warmup failed; will retry on first OCR request");
            } else {
                tracing::info!("Ollama OCR service is ready");
            }
        });
    }

    let addr = SocketAddr::from(([0, 0, 0, 0], port));
    let listener = TcpListener::bind(addr).await?;
    tracing::info!(%addr, "Recetario server listening");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    ollama_manager.shutdown().await;

    Ok(())
}

fn parse_env_bool(name: &str, default: bool) -> bool {
    match std::env::var(name) {
        Ok(val) => !matches!(
            val.trim().to_ascii_lowercase().as_str(),
            "false" | "0" | "no"
        ),
        Err(_) => default,
    }
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let terminate = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("Shutdown signal received");
}
