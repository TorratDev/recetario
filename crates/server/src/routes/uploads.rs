use axum::extract::{Multipart, Path, State};
use axum::http::{header, HeaderValue, StatusCode};
use axum::response::IntoResponse;
use axum::Json;
use chrono::Utc;
use image::imageops::FilterType;
use image::ImageFormat;
use recetario_core::UploadInfo;
use sqlx::Row;
use std::io::Cursor;
use uuid::Uuid;

use crate::auth::AuthUser;
use crate::error::AppError;
use crate::AppState;

pub const MAX_UPLOAD_BYTES: usize = 10 * 1024 * 1024;
pub const MAX_PDF_UPLOAD_BYTES: usize = 20 * 1024 * 1024;
const MAX_IMAGE_WIDTH: u32 = 1600;

pub async fn read_multipart_file(multipart: &mut Multipart) -> Result<Vec<u8>, AppError> {
    read_multipart_file_with_limit(multipart, MAX_UPLOAD_BYTES).await
}

pub async fn read_multipart_file_with_limit(
    multipart: &mut Multipart,
    max_bytes: usize,
) -> Result<Vec<u8>, AppError> {
    while let Some(field) = multipart
        .next_field()
        .await
        .map_err(|e| AppError::BadRequest(format!("Invalid multipart payload: {e}")))?
    {
        if field.name() == Some("file") {
            let bytes = field
                .bytes()
                .await
                .map_err(|e| AppError::BadRequest(format!("Failed to read file field: {e}")))?;
            if bytes.is_empty() {
                return Err(AppError::BadRequest("Uploaded file is empty".to_string()));
            }
            if bytes.len() > max_bytes {
                let mb = max_bytes / (1024 * 1024);
                return Err(AppError::BadRequest(format!(
                    "Uploaded file exceeds {mb} MB limit"
                )));
            }
            return Ok(bytes.to_vec());
        }
    }
    Err(AppError::BadRequest("Missing 'file' form field".to_string()))
}

pub async fn save_optimized_upload(
    state: &AppState,
    user_id: &str,
    raw_bytes: &[u8],
) -> Result<(UploadInfo, Vec<u8>), AppError> {
    let format = image::guess_format(raw_bytes)
        .map_err(|_| AppError::BadRequest("Unsupported or invalid image format".to_string()))?;

    if !matches!(
        format,
        ImageFormat::Jpeg | ImageFormat::Png | ImageFormat::Gif | ImageFormat::WebP
    ) {
        return Err(AppError::BadRequest(
            "Only JPEG, PNG, GIF, and WebP images are allowed".to_string(),
        ));
    }

    let img = image::load_from_memory_with_format(raw_bytes, format)
        .map_err(|_| AppError::BadRequest("Corrupted image file".to_string()))?;

    let resized = if img.width() > MAX_IMAGE_WIDTH {
        img.resize(MAX_IMAGE_WIDTH, u32::MAX, FilterType::Lanczos3)
    } else {
        img
    };

    let mut webp_bytes = Vec::new();
    resized
        .write_to(&mut Cursor::new(&mut webp_bytes), ImageFormat::WebP)
        .map_err(|e| AppError::Internal(format!("WebP encoding failed: {e}")))?;

    tokio::fs::create_dir_all(&state.upload_dir)
        .await
        .map_err(|e| AppError::Internal(format!("Failed to create upload directory: {e}")))?;

    let id = Uuid::new_v4().to_string();
    let filename = format!("{id}.webp");
    let dest = state.upload_dir.join(&filename);
    tokio::fs::write(&dest, &webp_bytes)
        .await
        .map_err(|e| AppError::Internal(format!("Failed to write upload file: {e}")))?;

    let now = Utc::now();
    let size_bytes = webp_bytes.len() as i64;
    let content_type = "image/webp".to_string();

    sqlx::query(
        "INSERT INTO uploads (id, user_id, filename, content_type, size_bytes, created_at)
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(user_id)
    .bind(&filename)
    .bind(&content_type)
    .bind(size_bytes)
    .bind(now.to_rfc3339())
    .execute(&state.pool)
    .await?;

    let info = UploadInfo {
        url: format!("/uploads/{id}"),
        id,
        filename,
        content_type,
        size_bytes,
        created_at: now,
    };
    Ok((info, webp_bytes))
}

pub async fn save_pdf_upload(
    state: &AppState,
    user_id: &str,
    raw_bytes: &[u8],
) -> Result<UploadInfo, AppError> {
    if !crate::pdf::is_pdf_bytes(raw_bytes) {
        return Err(AppError::BadRequest(
            "El archivo PDF no es válido.".to_string(),
        ));
    }

    tokio::fs::create_dir_all(&state.upload_dir)
        .await
        .map_err(|e| AppError::Internal(format!("Failed to create upload directory: {e}")))?;

    let id = Uuid::new_v4().to_string();
    let filename = format!("{id}.pdf");
    let dest = state.upload_dir.join(&filename);
    tokio::fs::write(&dest, raw_bytes)
        .await
        .map_err(|e| AppError::Internal(format!("Failed to write upload file: {e}")))?;

    let now = Utc::now();
    let size_bytes = raw_bytes.len() as i64;
    let content_type = "application/pdf".to_string();

    sqlx::query(
        "INSERT INTO uploads (id, user_id, filename, content_type, size_bytes, created_at)
         VALUES (?, ?, ?, ?, ?, ?)",
    )
    .bind(&id)
    .bind(user_id)
    .bind(&filename)
    .bind(&content_type)
    .bind(size_bytes)
    .bind(now.to_rfc3339())
    .execute(&state.pool)
    .await?;

    Ok(UploadInfo {
        url: format!("/uploads/{id}"),
        id,
        filename,
        content_type,
        size_bytes,
        created_at: now,
    })
}

pub async fn upload_image(
    State(state): State<AppState>,
    auth: AuthUser,
    mut multipart: Multipart,
) -> Result<(StatusCode, Json<UploadInfo>), AppError> {
    let raw = read_multipart_file(&mut multipart).await?;
    let (info, _) = save_optimized_upload(&state, &auth.user_id, &raw).await?;
    Ok((StatusCode::CREATED, Json(info)))
}

pub async fn serve_upload(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<impl IntoResponse, AppError> {
    let row = sqlx::query("SELECT filename, content_type FROM uploads WHERE id = ?")
        .bind(&id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Upload not found".to_string()))?;

    let filename: String = row.try_get("filename")?;
    let content_type: String = row.try_get("content_type")?;
    let file_path = state.upload_dir.join(&filename);

    let bytes = tokio::fs::read(&file_path)
        .await
        .map_err(|_| AppError::NotFound("Upload file missing".to_string()))?;

    let ct = HeaderValue::from_str(&content_type)
        .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream"));

    Ok((
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, ct),
            (
                header::CACHE_CONTROL,
                HeaderValue::from_static("public, max-age=31536000"),
            ),
        ],
        bytes,
    ))
}

pub async fn delete_upload(
    State(state): State<AppState>,
    auth: AuthUser,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    let row = sqlx::query("SELECT user_id, filename FROM uploads WHERE id = ?")
        .bind(&id)
        .fetch_optional(&state.pool)
        .await?
        .ok_or_else(|| AppError::NotFound("Upload not found".to_string()))?;

    let owner_id: String = row.try_get("user_id")?;
    if owner_id != auth.user_id && !auth.is_admin {
        return Err(AppError::Forbidden(
            "You do not have permission to delete this upload".to_string(),
        ));
    }

    let filename: String = row.try_get("filename")?;
    sqlx::query("DELETE FROM uploads WHERE id = ?")
        .bind(&id)
        .execute(&state.pool)
        .await?;

    let _ = tokio::fs::remove_file(state.upload_dir.join(&filename)).await;
    Ok(StatusCode::NO_CONTENT)
}
