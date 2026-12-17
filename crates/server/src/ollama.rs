use serde::{Deserialize, Serialize};
use std::process::Stdio;
use std::time::Duration;
use tokio::process::{Child, Command};
use tokio::sync::Mutex;

use crate::error::AppError;

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Deserialize)]
struct OllamaTagsResponse {
    #[serde(default)]
    models: Vec<OllamaTagModel>,
}

#[derive(Deserialize)]
struct OllamaTagModel {
    name: String,
}

#[derive(Serialize)]
struct OllamaPullRequest<'a> {
    name: &'a str,
    stream: bool,
}

/// Manages the lifecycle and model availability of an Ollama instance.
pub struct OllamaManager {
    base_url: String,
    model: String,
    auto_start: bool,
    auto_pull: bool,
    http_client: reqwest::Client,
    child: Mutex<Option<Child>>,
}

impl OllamaManager {
    /// Creates a new `OllamaManager`. Auto-start is only enabled when `auto_start`
    /// is true and `base_url` points to a local loopback address.
    pub fn new(
        base_url: String,
        model: String,
        auto_start: bool,
        auto_pull: bool,
        http_client: reqwest::Client,
    ) -> Self {
        let trimmed = base_url.trim_end_matches('/').to_string();
        let effective_auto_start = auto_start && is_local_url(&trimmed);
        Self {
            base_url: trimmed,
            model,
            auto_start: effective_auto_start,
            auto_pull,
            http_client,
            child: Mutex::new(None),
        }
    }

    /// Returns whether automatic local startup is enabled for this manager.
    pub fn auto_start_enabled(&self) -> bool {
        self.auto_start
    }

    /// Checks whether the Ollama HTTP API responds successfully to `/api/tags`.
    pub async fn is_healthy(&self) -> bool {
        let url = format!("{}/api/tags", self.base_url);
        match self
            .http_client
            .get(&url)
            .timeout(Duration::from_secs(2))
            .send()
            .await
        {
            Ok(resp) => resp.status().is_success(),
            Err(_) => false,
        }
    }

    /// Ensures Ollama is reachable (starting it locally if configured) and that
    /// the configured vision model is available (pulling it if configured).
    pub async fn ensure_ready(&self) -> Result<(), AppError> {
        if !self.is_healthy().await {
            if !self.auto_start {
                return Err(AppError::ServiceUnavailable(
                    "El servicio de OCR (Ollama) no está disponible. Verifica que Ollama esté ejecutándose."
                        .to_string(),
                ));
            }

            let mut guard = self.child.lock().await;
            if !self.is_healthy().await {
                if let Some(existing) = guard.as_mut() {
                    match existing.try_wait() {
                        Ok(Some(_)) | Err(_) => {
                            *guard = None;
                        }
                        Ok(None) => {}
                    }
                }

                if guard.is_none() {
                    let mut cmd = Command::new("ollama");
                    cmd.arg("serve")
                        .stdin(Stdio::null())
                        .stdout(Stdio::null())
                        .stderr(Stdio::null())
                        .kill_on_drop(true);

                    #[cfg(windows)]
                    cmd.creation_flags(CREATE_NO_WINDOW);

                    let child = cmd.spawn().map_err(|e| {
                        if e.kind() == std::io::ErrorKind::NotFound {
                            tracing::error!("`ollama` binary not found in PATH");
                            AppError::ServiceUnavailable(
                                "Ollama no está instalado en este equipo. Instálalo desde https://ollama.com o ejecuta el proyecto con Docker Compose."
                                    .to_string(),
                            )
                        } else {
                            tracing::error!(error = %e, "Failed to spawn `ollama serve`");
                            AppError::ServiceUnavailable(
                                "No se pudo iniciar el servicio de OCR (Ollama) automáticamente."
                                    .to_string(),
                            )
                        }
                    })?;

                    tracing::info!(pid = ?child.id(), "Started local `ollama serve` process");
                    *guard = Some(child);
                }

                let mut ready = false;
                for _ in 0..60 {
                    if let Some(child) = guard.as_mut()
                        && let Ok(Some(status)) = child.try_wait()
                    {
                        tracing::error!(%status, "Local `ollama serve` exited prematurely");
                        *guard = None;
                        return Err(AppError::ServiceUnavailable(
                            "No se pudo iniciar el servicio de OCR (Ollama) automáticamente."
                                .to_string(),
                        ));
                    }

                    tokio::time::sleep(Duration::from_millis(250)).await;
                    if self.is_healthy().await {
                        ready = true;
                        break;
                    }
                }

                if !ready {
                    return Err(AppError::ServiceUnavailable(
                        "El servicio de OCR (Ollama) tardó demasiado en iniciar. Inténtalo de nuevo en unos segundos."
                            .to_string(),
                    ));
                }
            }
        }

        self.ensure_model_available().await
    }

    async fn ensure_model_available(&self) -> Result<(), AppError> {
        let tags_url = format!("{}/api/tags", self.base_url);
        let resp = self
            .http_client
            .get(&tags_url)
            .timeout(Duration::from_secs(5))
            .send()
            .await
            .map_err(|e| {
                tracing::error!(url = %tags_url, error = %e, "Failed to query Ollama tags");
                AppError::ServiceUnavailable(
                    "El servicio de OCR (Ollama) no está disponible. Verifica que Ollama esté ejecutándose."
                        .to_string(),
                )
            })?;

        if !resp.status().is_success() {
            let status = resp.status();
            tracing::error!(%status, "Ollama `/api/tags` returned non-success status");
            return Err(AppError::BadGateway(format!(
                "El servicio de OCR devolvió un error (HTTP {status}). Verifica que el modelo de visión esté disponible."
            )));
        }

        let tags: OllamaTagsResponse = resp.json().await.map_err(|e| {
            tracing::error!(error = %e, "Invalid JSON from Ollama `/api/tags`");
            AppError::BadGateway(
                "No se pudo consultar la lista de modelos disponibles en Ollama.".to_string(),
            )
        })?;

        if tags
            .models
            .iter()
            .any(|m| model_matches(&m.name, &self.model))
        {
            return Ok(());
        }

        if !self.auto_pull {
            return Err(AppError::BadGateway(format!(
                "El modelo de visión '{}' no está descargado en Ollama. Ejecuta `ollama pull {}`.",
                self.model, self.model
            )));
        }

        tracing::info!(model = %self.model, "Pulling missing Ollama vision model");
        let pull_url = format!("{}/api/pull", self.base_url);
        let pull_resp = self
            .http_client
            .post(&pull_url)
            .json(&OllamaPullRequest {
                name: &self.model,
                stream: false,
            })
            .send()
            .await
            .map_err(|e| {
                tracing::error!(model = %self.model, error = %e, "Failed to pull Ollama model");
                AppError::BadGateway(format!(
                    "No se pudo descargar el modelo de visión '{}' en Ollama.",
                    self.model
                ))
            })?;

        if !pull_resp.status().is_success() {
            let status = pull_resp.status();
            let body = pull_resp.text().await.unwrap_or_default();
            tracing::error!(model = %self.model, %status, body = %body, "Ollama `/api/pull` failed");
            return Err(AppError::BadGateway(format!(
                "No se pudo descargar el modelo de visión '{}' en Ollama.",
                self.model
            )));
        }

        Ok(())
    }

    /// Terminates the managed `ollama serve` child process, if any was spawned.
    pub async fn shutdown(&self) {
        let mut guard = self.child.lock().await;
        if let Some(mut child) = guard.take() {
            tracing::info!("Shutting down managed `ollama serve` process");
            let _ = child.kill().await;
            let _ = child.wait().await;
        }
    }
}

/// Returns true if `url` targets a local loopback host (`localhost`, `127.0.0.1`, `::1`).
pub fn is_local_url(url: &str) -> bool {
    let without_scheme = url
        .trim()
        .strip_prefix("http://")
        .or_else(|| url.trim().strip_prefix("https://"))
        .unwrap_or(url.trim());

    let authority = without_scheme.split('/').next().unwrap_or("");
    let host = if authority.starts_with('[') {
        match authority.find(']') {
            Some(end) => &authority[..=end],
            None => authority,
        }
    } else if authority == "::1" {
        "::1"
    } else {
        authority.split(':').next().unwrap_or("")
    };

    matches!(
        host.to_ascii_lowercase().as_str(),
        "localhost" | "127.0.0.1" | "::1" | "[::1]"
    )
}

/// Returns true if `installed` matches `requested` (accounting for implicit `:latest`).
pub fn model_matches(installed: &str, requested: &str) -> bool {
    installed == requested || (!requested.contains(':') && installed == format!("{requested}:latest"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::routing::{get, post};
    use axum::{Json, Router};
    use serde_json::json;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use tokio::net::TcpListener;

    #[test]
    fn is_local_url_identifies_loopback_hosts() {
        assert!(is_local_url("http://localhost:11434"));
        assert!(is_local_url("https://localhost"));
        assert!(is_local_url("http://127.0.0.1:11434"));
        assert!(is_local_url("http://[::1]:11434"));
        assert!(is_local_url("http://::1"));

        assert!(!is_local_url("http://ollama:11434"));
        assert!(!is_local_url("https://api.example.com"));
        assert!(!is_local_url("http://192.168.1.10:11434"));
    }

    #[test]
    fn model_matches_handles_implicit_latest_tag() {
        assert!(model_matches("qwen2.5vl:latest", "qwen2.5vl"));
        assert!(model_matches("qwen2.5vl", "qwen2.5vl"));
        assert!(model_matches("qwen2.5vl:7b", "qwen2.5vl:7b"));

        assert!(!model_matches("qwen2.5vl:latest", "qwen2.5vl:7b"));
        assert!(!model_matches("llama3.2:latest", "qwen2.5vl"));
    }

    async fn spawn_mock_ollama(app: Router) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        format!("http://{addr}")
    }

    #[tokio::test]
    async fn ensure_ready_succeeds_when_model_present() {
        let app = Router::new().route(
            "/api/tags",
            get(|| async { Json(json!({ "models": [{ "name": "qwen2.5vl:latest" }] })) }),
        );
        let base_url = spawn_mock_ollama(app).await;
        let manager = OllamaManager::new(
            base_url,
            "qwen2.5vl".to_string(),
            false,
            true,
            reqwest::Client::new(),
        );

        assert!(manager.ensure_ready().await.is_ok());
    }

    #[tokio::test]
    async fn ensure_ready_pulls_missing_model_when_auto_pull_enabled() {
        let pulled = Arc::new(AtomicBool::new(false));
        let pulled_clone = pulled.clone();

        let app = Router::new()
            .route(
                "/api/tags",
                get(|| async { Json(json!({ "models": [] })) }),
            )
            .route(
                "/api/pull",
                post(move || {
                    let flag = pulled_clone.clone();
                    async move {
                        flag.store(true, Ordering::SeqCst);
                        Json(json!({ "status": "success" }))
                    }
                }),
            );
        let base_url = spawn_mock_ollama(app).await;
        let manager = OllamaManager::new(
            base_url,
            "qwen2.5vl".to_string(),
            false,
            true,
            reqwest::Client::new(),
        );

        assert!(manager.ensure_ready().await.is_ok());
        assert!(pulled.load(Ordering::SeqCst));
    }

    #[tokio::test]
    async fn ensure_ready_returns_bad_gateway_when_model_missing_and_auto_pull_disabled() {
        let app = Router::new().route(
            "/api/tags",
            get(|| async { Json(json!({ "models": [] })) }),
        );
        let base_url = spawn_mock_ollama(app).await;
        let manager = OllamaManager::new(
            base_url,
            "qwen2.5vl".to_string(),
            false,
            false,
            reqwest::Client::new(),
        );

        let err = manager.ensure_ready().await.unwrap_err();
        assert!(matches!(err, AppError::BadGateway(_)));
    }

    #[tokio::test]
    async fn ensure_ready_returns_service_unavailable_when_unreachable_and_auto_start_disabled() {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        drop(listener);

        let manager = OllamaManager::new(
            format!("http://{addr}"),
            "qwen2.5vl".to_string(),
            false,
            true,
            reqwest::Client::new(),
        );

        let err = manager.ensure_ready().await.unwrap_err();
        assert!(matches!(err, AppError::ServiceUnavailable(_)));
    }
}
