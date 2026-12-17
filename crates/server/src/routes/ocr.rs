use axum::extract::{Multipart, State};
use axum::Json;
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use recetario_core::{CreateRecipeRequest, OcrRecipeDraftResponse};
use serde::{Deserialize, Serialize};

use crate::auth::AuthUser;
use crate::error::AppError;
use crate::routes::uploads::{read_multipart_file, save_optimized_upload};
use crate::AppState;

#[derive(Serialize)]
struct OllamaChatRequest<'a> {
    model: &'a str,
    stream: bool,
    format: &'a str,
    keep_alive: &'a str,
    messages: Vec<OllamaMessage<'a>>,
}

#[derive(Serialize)]
struct OllamaMessage<'a> {
    role: &'a str,
    content: &'a str,
    images: Vec<String>,
}

#[derive(Deserialize)]
struct OllamaChatResponse {
    message: OllamaResponseMessage,
}

#[derive(Deserialize)]
struct OllamaResponseMessage {
    content: String,
}

const OCR_PROMPT: &str = r#"You are a culinary transcription assistant. Read the recipe in this photo (handwritten or printed, in Spanish or English) and return ONLY a valid JSON object matching this exact schema:
{
  "title": "string",
  "description": "string",
  "prep_time": 0,
  "cook_time": 0,
  "servings": 4,
  "difficulty": "easy" | "medium" | "hard",
  "category": "string",
  "cuisine": "string",
  "ingredients": [
    { "name": "string", "quantity": 200.0, "unit": "g", "amount_text": "200 g", "notes": null }
  ],
  "instructions": [
    { "text": "string", "duration_minutes": null, "temperature": null }
  ],
  "tags": ["string"]
}
Preserve the original language of the recipe (Spanish if written in Spanish). If a numeric quantity is unclear (e.g. "al gusto"), set "quantity": null and put the phrase in "amount_text"."#;

pub async fn scan_handwritten_recipe(
    State(state): State<AppState>,
    auth: AuthUser,
    mut multipart: Multipart,
) -> Result<Json<OcrRecipeDraftResponse>, AppError> {
    let raw = read_multipart_file(&mut multipart).await?;
    let (upload, webp_bytes) = save_optimized_upload(&state, &auth.user_id, &raw).await?;

    state.ollama.ensure_ready().await?;

    let encoded_img = STANDARD.encode(&webp_bytes);
    let endpoint = format!("{}/api/chat", state.ollama_url.trim_end_matches('/'));

    let payload = OllamaChatRequest {
        model: &state.ollama_vision_model,
        stream: false,
        format: "json",
        keep_alive: state.ollama.keep_alive(),
        messages: vec![OllamaMessage {
            role: "user",
            content: OCR_PROMPT,
            images: vec![encoded_img],
        }],
    };

    let resp = state
        .http_client
        .post(&endpoint)
        .json(&payload)
        .send()
        .await
        .map_err(|e| {
            tracing::error!(endpoint = %endpoint, error = %e, "Ollama vision service unreachable");
            AppError::ServiceUnavailable(
                "El servicio de OCR (Ollama) no está disponible. Verifica que Ollama esté ejecutándose."
                    .to_string(),
            )
        })?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        tracing::error!(status = %status, body = %body, "Ollama returned error status");
        return Err(AppError::BadGateway(format!(
            "El servicio de OCR devolvió un error (HTTP {status}). Verifica que el modelo de visión esté disponible."
        )));
    }

    let chat_resp: OllamaChatResponse = resp.json().await.map_err(|e| {
        tracing::error!(error = %e, "Invalid response from Ollama");
        AppError::BadGateway(
            "No se pudo interpretar una receta válida a partir de la imagen.".to_string(),
        )
    })?;

    let mut draft: CreateRecipeRequest = serde_json::from_str(&chat_resp.message.content)
        .map_err(|e| {
            tracing::error!(error = %e, content = %chat_resp.message.content, "Ollama returned non-schema JSON for recipe OCR");
            AppError::BadGateway(
                "No se pudo interpretar una receta válida a partir de la imagen.".to_string(),
            )
        })?;

    draft.source_scan_upload_id = Some(upload.id.clone());

    Ok(Json(OcrRecipeDraftResponse {
        draft,
        source_scan_upload_id: upload.id,
        scan_url: upload.url,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{build_router, db, default_leptos_options};
    use axum::body::to_bytes;
    use axum::http::StatusCode;
    use axum::response::IntoResponse;
    use recetario_core::ApiErrorBody;
    use std::path::PathBuf;
    use tokio::net::TcpListener;

    #[tokio::test]
    async fn service_unavailable_error_preserves_status_code_and_message() {
        let msg = "El servicio de OCR (Ollama) no está disponible.".to_string();
        let resp = AppError::ServiceUnavailable(msg.clone()).into_response();
        assert_eq!(resp.status(), StatusCode::SERVICE_UNAVAILABLE);

        let bytes = to_bytes(resp.into_body(), usize::MAX).await.unwrap();
        let body: ApiErrorBody = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(body.code, "SERVICE_UNAVAILABLE");
        assert_eq!(body.message, msg);
        assert!(body.details.is_empty());
    }

    #[tokio::test]
    async fn bad_gateway_error_preserves_status_code_and_message() {
        let msg = "No se pudo interpretar una receta válida.".to_string();
        let resp = AppError::BadGateway(msg.clone()).into_response();
        assert_eq!(resp.status(), StatusCode::BAD_GATEWAY);

        let bytes = to_bytes(resp.into_body(), usize::MAX).await.unwrap();
        let body: ApiErrorBody = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(body.code, "OCR_ERROR");
        assert_eq!(body.message, msg);
        assert!(body.details.is_empty());
    }

    #[tokio::test]
    async fn ocr_endpoint_without_auth_returns_401_api_error_body() {
        let pool = db::create_pool("sqlite::memory:").await.unwrap();
        let state = AppState::new(
            pool,
            "test-secret".to_string(),
            default_leptos_options(),
            PathBuf::from("/tmp/recetario-test-uploads"),
            "http://127.0.0.1:11434".to_string(),
            "qwen2.5vl".to_string(),
        );
        let app = build_router(state);
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();

        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let client = reqwest::Client::new();
        let resp = client
            .post(format!("http://{addr}/api/v1/recipes/ocr"))
            .send()
            .await
            .unwrap();

        assert_eq!(resp.status(), reqwest::StatusCode::UNAUTHORIZED);
        let body: ApiErrorBody = resp.json().await.unwrap();
        assert_eq!(body.code, "UNAUTHORIZED");
        assert!(!body.message.is_empty());
    }
}
