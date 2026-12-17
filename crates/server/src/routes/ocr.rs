use axum::extract::{Multipart, State};
use axum::Json;
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use recetario_core::{CreateRecipeRequest, OcrRecipeDraftResponse};
use serde::{Deserialize, Serialize};

use crate::auth::AuthUser;
use crate::error::AppError;
use crate::pdf::{extract_pdf_content, is_pdf_bytes, ExtractedPdfContent};
use crate::routes::uploads::{
    read_multipart_file_with_limit, save_optimized_upload, save_pdf_upload, MAX_PDF_UPLOAD_BYTES,
    MAX_UPLOAD_BYTES,
};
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
    #[serde(skip_serializing_if = "Vec::is_empty")]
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

#[derive(Deserialize)]
struct OcrRecipesEnvelope {
    recipes: Vec<CreateRecipeRequest>,
}

const OCR_PROMPT: &str = r#"You are a culinary transcription assistant. Read ALL recipes visible in this photo (handwritten or printed, in Spanish or English — there may be one recipe or multiple recipes on the same page/image) and return ONLY a valid JSON object matching this exact schema:
{
  "recipes": [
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
  ]
}
Preserve the original language of each recipe (Spanish if written in Spanish). Extract every distinct recipe into its own element in "recipes". If a numeric quantity is unclear (e.g. "al gusto"), set "quantity": null and put the phrase in "amount_text"."#;

const PDF_TEXT_PROMPT: &str = r#"You are a culinary transcription assistant. Read ALL recipes present in the following PDF text (in Spanish or English — there may be one recipe or multiple recipes across pages) and return ONLY a valid JSON object matching this exact schema:
{
  "recipes": [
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
  ]
}
Preserve the original language of each recipe (Spanish if written in Spanish). Extract every distinct recipe into its own element in "recipes". If a numeric quantity is unclear (e.g. "al gusto"), set "quantity": null and put the phrase in "amount_text". If this text chunk contains no recipes (for example a cover page or index), return {"recipes": []}."#;

fn parse_ocr_drafts(content: &str) -> Result<Vec<CreateRecipeRequest>, serde_json::Error> {
    if let Ok(envelope) = serde_json::from_str::<OcrRecipesEnvelope>(content) {
        return Ok(envelope.recipes);
    }
    if let Ok(list) = serde_json::from_str::<Vec<CreateRecipeRequest>>(content) {
        return Ok(list);
    }
    serde_json::from_str::<CreateRecipeRequest>(content).map(|single| vec![single])
}

async fn request_ollama_drafts(
    state: &AppState,
    content: &str,
    images: Vec<String>,
    parse_err_msg: &str,
) -> Result<Vec<CreateRecipeRequest>, AppError> {
    let endpoint = format!("{}/api/chat", state.ollama_url.trim_end_matches('/'));

    let payload = OllamaChatRequest {
        model: &state.ollama_vision_model,
        stream: false,
        format: "json",
        keep_alive: state.ollama.keep_alive(),
        messages: vec![OllamaMessage {
            role: "user",
            content,
            images,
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
        AppError::BadGateway(parse_err_msg.to_string())
    })?;

    parse_ocr_drafts(&chat_resp.message.content).map_err(|e| {
        tracing::error!(error = %e, content = %chat_resp.message.content, "Ollama returned non-schema JSON for recipe OCR");
        AppError::BadGateway(parse_err_msg.to_string())
    })
}

pub async fn scan_handwritten_recipe(
    State(state): State<AppState>,
    auth: AuthUser,
    mut multipart: Multipart,
) -> Result<Json<OcrRecipeDraftResponse>, AppError> {
    let raw = read_multipart_file_with_limit(&mut multipart, MAX_PDF_UPLOAD_BYTES).await?;

    let (upload, mut drafts) = if is_pdf_bytes(&raw) {
        let extracted = extract_pdf_content(raw.clone()).await?;
        let upload = save_pdf_upload(&state, &auth.user_id, &raw).await?;
        state.ollama.ensure_ready().await?;

        let mut all_drafts = Vec::new();
        match extracted {
            ExtractedPdfContent::TextChunks(chunks) => {
                for chunk in chunks {
                    let prompt = format!("{PDF_TEXT_PROMPT}\n\nTexto del documento PDF:\n{chunk}");
                    let chunk_drafts = request_ollama_drafts(
                        &state,
                        &prompt,
                        Vec::new(),
                        "No se pudieron interpretar recetas válidas a partir del PDF.",
                    )
                    .await?;
                    all_drafts.extend(chunk_drafts);
                }
            }
            ExtractedPdfContent::PageImages(webp_pages) => {
                for webp_bytes in webp_pages {
                    let encoded = STANDARD.encode(&webp_bytes);
                    let page_drafts = request_ollama_drafts(
                        &state,
                        OCR_PROMPT,
                        vec![encoded],
                        "No se pudieron interpretar recetas válidas a partir del PDF.",
                    )
                    .await?;
                    all_drafts.extend(page_drafts);
                }
            }
        }

        all_drafts.retain(|d| !d.title.trim().is_empty());
        if all_drafts.is_empty() {
            return Err(AppError::BadGateway(
                "No se pudo interpretar ninguna receta válida a partir del PDF.".to_string(),
            ));
        }
        (upload, all_drafts)
    } else {
        if raw.len() > MAX_UPLOAD_BYTES {
            return Err(AppError::BadRequest(
                "Uploaded file exceeds 10 MB limit".to_string(),
            ));
        }
        let (upload, webp_bytes) = save_optimized_upload(&state, &auth.user_id, &raw).await?;
        state.ollama.ensure_ready().await?;

        let encoded_img = STANDARD.encode(&webp_bytes);
        let drafts = request_ollama_drafts(
            &state,
            OCR_PROMPT,
            vec![encoded_img],
            "No se pudo interpretar una receta válida a partir de la imagen.",
        )
        .await?;

        if drafts.is_empty() {
            return Err(AppError::BadGateway(
                "No se pudo interpretar ninguna receta válida a partir de la imagen.".to_string(),
            ));
        }
        (upload, drafts)
    };

    for draft in &mut drafts {
        draft.source_scan_upload_id = Some(upload.id.clone());
        draft.servings = draft.servings.max(1);
    }

    let primary = drafts[0].clone();

    Ok(Json(OcrRecipeDraftResponse {
        draft: primary,
        drafts,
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

    #[test]
    fn parse_ocr_drafts_supports_multi_recipe_envelope() {
        let json = r#"{
            "recipes": [
                { "title": "Tortilla de patatas", "servings": 4 },
                { "title": "Gazpacho andaluz", "servings": 2 }
            ]
        }"#;
        let drafts = parse_ocr_drafts(json).unwrap();
        assert_eq!(drafts.len(), 2);
        assert_eq!(drafts[0].title, "Tortilla de patatas");
        assert_eq!(drafts[1].title, "Gazpacho andaluz");
    }

    #[test]
    fn parse_ocr_drafts_supports_single_recipe_envelope() {
        let json = r#"{ "recipes": [{ "title": "Paella" }] }"#;
        let drafts = parse_ocr_drafts(json).unwrap();
        assert_eq!(drafts.len(), 1);
        assert_eq!(drafts[0].title, "Paella");
    }

    #[test]
    fn parse_ocr_drafts_supports_bare_array_fallback() {
        let json = r#"[{ "title": "Receta A" }, { "title": "Receta B" }]"#;
        let drafts = parse_ocr_drafts(json).unwrap();
        assert_eq!(drafts.len(), 2);
        assert_eq!(drafts[0].title, "Receta A");
        assert_eq!(drafts[1].title, "Receta B");
    }

    #[test]
    fn parse_ocr_drafts_supports_legacy_single_object_fallback() {
        let json = r#"{ "title": "Salmorejo", "servings": 3 }"#;
        let drafts = parse_ocr_drafts(json).unwrap();
        assert_eq!(drafts.len(), 1);
        assert_eq!(drafts[0].title, "Salmorejo");
    }

    #[test]
    fn parse_ocr_drafts_returns_empty_vec_when_recipes_array_empty() {
        let json = r#"{ "recipes": [] }"#;
        let drafts = parse_ocr_drafts(json).unwrap();
        assert!(drafts.is_empty());
    }

    #[test]
    fn ocr_response_deserializes_legacy_json_without_drafts_field() {
        let raw = r#"{
            "draft": { "title": "Tortilla" },
            "source_scan_upload_id": "u1",
            "scan_url": "/uploads/u1"
        }"#;
        let resp: OcrRecipeDraftResponse = serde_json::from_str(raw).unwrap();
        assert!(resp.drafts.is_empty());
        let drafts = resp.into_drafts();
        assert_eq!(drafts.len(), 1);
        assert_eq!(drafts[0].title, "Tortilla");
    }

    #[tokio::test]
    async fn ocr_endpoint_extracts_multiple_recipes_from_pdf_and_serves_pdf_upload() {
        use axum::routing::{get, post};
        use axum::Router;
        use recetario_core::{AuthResponse, RegisterRequest};
        use std::sync::Arc;
        use tokio::sync::Mutex;

        let captured_chat = Arc::new(Mutex::new(None::<serde_json::Value>));
        let captured_clone = captured_chat.clone();

        let ollama_app = Router::new()
            .route(
                "/api/tags",
                get(|| async {
                    Json(serde_json::json!({ "models": [{ "name": "qwen2.5vl:latest" }] }))
                }),
            )
            .route(
                "/api/chat",
                post(move |Json(body): Json<serde_json::Value>| {
                    let slot = captured_clone.clone();
                    async move {
                        *slot.lock().await = Some(body);
                        Json(serde_json::json!({
                            "message": {
                                "content": r#"{"recipes":[
                                    {"title":"Tortilla de patatas","servings":4,"ingredients":[{"name":"Patatas","quantity":500.0,"unit":"g","amount_text":"500 g"}],"instructions":[{"text":"Freir las patatas"}]},
                                    {"title":"Gazpacho andaluz","servings":2,"ingredients":[{"name":"Tomates","quantity":1.0,"unit":"kg","amount_text":"1 kg"}],"instructions":[{"text":"Triturar todo"}]}
                                ]}"#
                            }
                        }))
                    }
                }),
            );
        let ollama_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let ollama_addr = ollama_listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(ollama_listener, ollama_app).await.unwrap();
        });

        let upload_dir = std::env::temp_dir().join(format!("recetario-pdf-test-{}", uuid::Uuid::new_v4()));
        let pool = db::create_pool("sqlite::memory:").await.unwrap();
        let state = AppState::new(
            pool,
            "test-secret".to_string(),
            default_leptos_options(),
            upload_dir.clone(),
            format!("http://{ollama_addr}"),
            "qwen2.5vl".to_string(),
        );
        let app = build_router(state);
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });

        let client = reqwest::Client::new();
        let auth: AuthResponse = client
            .post(format!("http://{addr}/api/v1/auth/register"))
            .json(&RegisterRequest {
                email: "pdfuser@example.com".to_string(),
                username: "pdfuser".to_string(),
                password: "password123".to_string(),
                first_name: "Ana".to_string(),
                last_name: "Chef".to_string(),
            })
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();

        let pdf_bytes = crate::pdf::tests::build_test_pdf(&[
            "Tortilla de patatas\nIngredientes: 500 g patatas, 4 huevos.",
            "Gazpacho andaluz\nIngredientes: 1 kg tomates maduros, pepino.",
        ]);
        let boundary = "----recetario-test-boundary";
        let mut multipart_body = Vec::new();
        multipart_body.extend_from_slice(
            format!(
                "--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"recetario.pdf\"\r\nContent-Type: application/pdf\r\n\r\n"
            )
            .as_bytes(),
        );
        multipart_body.extend_from_slice(&pdf_bytes);
        multipart_body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());

        let resp = client
            .post(format!("http://{addr}/api/v1/recipes/ocr"))
            .bearer_auth(&auth.access_token)
            .header(
                reqwest::header::CONTENT_TYPE,
                format!("multipart/form-data; boundary={boundary}"),
            )
            .body(multipart_body)
            .send()
            .await
            .unwrap();

        assert_eq!(resp.status(), reqwest::StatusCode::OK);
        let ocr_resp: OcrRecipeDraftResponse = resp.json().await.unwrap();
        assert_eq!(ocr_resp.drafts.len(), 2);
        assert_eq!(ocr_resp.drafts[0].title, "Tortilla de patatas");
        assert_eq!(ocr_resp.drafts[1].title, "Gazpacho andaluz");
        assert_eq!(
            ocr_resp.drafts[0].source_scan_upload_id.as_deref(),
            Some(ocr_resp.source_scan_upload_id.as_str())
        );

        let chat_payload = captured_chat.lock().await.clone().unwrap();
        let msg = &chat_payload["messages"][0];
        assert!(msg.get("images").is_none());
        let content_str = msg["content"].as_str().unwrap();
        assert!(content_str.contains("Tortilla de patatas"));
        assert!(content_str.contains("Gazpacho andaluz"));

        let upload_resp = client
            .get(format!("http://{addr}{}", ocr_resp.scan_url))
            .send()
            .await
            .unwrap();
        assert_eq!(upload_resp.status(), reqwest::StatusCode::OK);
        assert_eq!(
            upload_resp.headers().get(reqwest::header::CONTENT_TYPE).unwrap(),
            "application/pdf"
        );

        let _ = tokio::fs::remove_dir_all(&upload_dir).await;
    }
}
