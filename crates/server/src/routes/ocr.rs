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

    let encoded_img = STANDARD.encode(&webp_bytes);
    let endpoint = format!("{}/api/chat", state.ollama_url.trim_end_matches('/'));

    let payload = OllamaChatRequest {
        model: &state.ollama_vision_model,
        stream: false,
        format: "json",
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
            AppError::Internal(format!(
                "Local Ollama vision service unreachable at {endpoint}: {e}"
            ))
        })?;

    if !resp.status().is_success() {
        let status = resp.status();
        let body = resp.text().await.unwrap_or_default();
        return Err(AppError::Internal(format!(
            "Ollama returned status {status}: {body}"
        )));
    }

    let chat_resp: OllamaChatResponse = resp
        .json()
        .await
        .map_err(|e| AppError::Internal(format!("Invalid response from Ollama: {e}")))?;

    let mut draft: CreateRecipeRequest = serde_json::from_str(&chat_resp.message.content)
        .map_err(|e| {
            AppError::Internal(format!(
                "Ollama returned non-schema JSON for recipe OCR: {e}"
            ))
        })?;

    draft.source_scan_upload_id = Some(upload.id.clone());

    Ok(Json(OcrRecipeDraftResponse {
        draft,
        source_scan_upload_id: upload.id,
        scan_url: upload.url,
    }))
}
