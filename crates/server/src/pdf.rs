use std::io::Cursor;

use image::imageops::FilterType;
use image::{DynamicImage, GrayImage, ImageFormat, RgbImage};
use pdf_extract::{Document, Stream};

use crate::error::AppError;

pub const MAX_PDF_PAGES: usize = 50;
pub const MAX_SCANNED_PDF_PAGES: usize = 15;
pub const MAX_TEXT_CHUNK_CHARS: usize = 12_000;
pub const MIN_MEANINGFUL_TEXT_CHARS: usize = 30;
pub const MAX_EXTRACTED_IMAGE_WIDTH: u32 = 1600;

/// Extracted content from an uploaded PDF, either grouped text chunks or rendered/embedded page images.
#[derive(Debug, PartialEq, Eq)]
pub enum ExtractedPdfContent {
    TextChunks(Vec<String>),
    PageImages(Vec<Vec<u8>>),
}

/// Returns true if `raw` begins with the PDF file signature (`%PDF-`).
pub fn is_pdf_bytes(raw: &[u8]) -> bool {
    raw.starts_with(b"%PDF-")
}

/// Groups non-empty page texts into chunks no larger than `max_chars` (unless a single page exceeds it).
pub fn chunk_page_texts(pages: &[String], max_chars: usize) -> Vec<String> {
    let mut chunks = Vec::new();
    let mut current = String::new();

    for (idx, page) in pages.iter().enumerate() {
        let trimmed = page.trim();
        if trimmed.is_empty() {
            continue;
        }
        let formatted = format!("--- Página {} ---\n{trimmed}", idx + 1);
        if !current.is_empty() && current.chars().count() + 2 + formatted.chars().count() > max_chars {
            chunks.push(std::mem::take(&mut current));
        }
        if !current.is_empty() {
            current.push_str("\n\n");
        }
        current.push_str(&formatted);
    }

    if !current.is_empty() {
        chunks.push(current);
    }

    chunks
}

/// Extracts text chunks or fallback embedded page images from raw PDF bytes.
pub async fn extract_pdf_content(raw_bytes: Vec<u8>) -> Result<ExtractedPdfContent, AppError> {
    if !is_pdf_bytes(&raw_bytes) {
        return Err(AppError::BadRequest(
            "El archivo seleccionado no es un PDF válido.".to_string(),
        ));
    }

    let result = tokio::task::spawn_blocking(move || {
        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            extract_pdf_content_sync(&raw_bytes)
        }))
    })
    .await
    .map_err(|e| AppError::Internal(format!("PDF extraction task failed: {e}")))?;

    match result {
        Ok(inner) => inner,
        Err(_) => Err(AppError::BadRequest(
            "No se pudo procesar el PDF porque tiene un formato dañado o no soportado.".to_string(),
        )),
    }
}

fn extract_pdf_content_sync(raw_bytes: &[u8]) -> Result<ExtractedPdfContent, AppError> {
    if let Ok(mut pages) = pdf_extract::extract_text_from_mem_by_pages(raw_bytes) {
        if pages.len() > MAX_PDF_PAGES {
            pages.truncate(MAX_PDF_PAGES);
        }
        let non_ws_chars: usize = pages
            .iter()
            .map(|p| p.chars().filter(|c| !c.is_whitespace()).count())
            .sum();

        if non_ws_chars >= MIN_MEANINGFUL_TEXT_CHARS {
            let chunks = chunk_page_texts(&pages, MAX_TEXT_CHUNK_CHARS);
            if !chunks.is_empty() {
                return Ok(ExtractedPdfContent::TextChunks(chunks));
            }
        }
    }

    let doc = Document::load_mem(raw_bytes).map_err(|_| {
        AppError::BadRequest(
            "No se pudo leer el archivo PDF. Asegúrate de que no esté dañado.".to_string(),
        )
    })?;

    if doc.is_encrypted() {
        return Err(AppError::BadRequest(
            "El PDF está protegido con contraseña y no se puede leer.".to_string(),
        ));
    }

    let mut images = Vec::new();
    for (_, page_id) in doc.get_pages().into_iter().take(MAX_SCANNED_PDF_PAGES) {
        let Ok(page_images) = doc.get_page_images(page_id) else {
            continue;
        };
        for img in page_images {
            if let Some(webp_bytes) = decode_pdf_image_to_webp(&img) {
                images.push(webp_bytes);
            }
        }
    }

    if images.is_empty() {
        return Err(AppError::BadRequest(
            "No se pudo extraer texto ni imágenes legibles del PDF. Asegúrate de que no esté dañado ni protegido con contraseña.".to_string(),
        ));
    }

    Ok(ExtractedPdfContent::PageImages(images))
}

fn decode_pdf_image_to_webp(img: &pdf_extract::xobject::PdfImage<'_>) -> Option<Vec<u8>> {
    let dynamic = image::load_from_memory(img.content).ok().or_else(|| {
        let width = u32::try_from(img.width).ok()?;
        let height = u32::try_from(img.height).ok()?;
        if width == 0 || height == 0 || img.bits_per_component.unwrap_or(8) != 8 {
            return None;
        }

        let decompressed;
        let pixels = if img
            .filters
            .as_ref()
            .is_some_and(|f| f.iter().any(|name| name == "FlateDecode"))
        {
            decompressed = Stream::new(img.origin_dict.clone(), img.content.to_vec())
                .decompressed_content()
                .ok()?;
            decompressed.as_slice()
        } else {
            img.content
        };

        match img.color_space.as_deref() {
            Some("DeviceGray") => {
                GrayImage::from_raw(width, height, pixels.to_vec()).map(DynamicImage::ImageLuma8)
            }
            Some("DeviceRGB") | None => {
                RgbImage::from_raw(width, height, pixels.to_vec()).map(DynamicImage::ImageRgb8)
            }
            _ => None,
        }
    })?;

    let resized = if dynamic.width() > MAX_EXTRACTED_IMAGE_WIDTH {
        dynamic.resize(MAX_EXTRACTED_IMAGE_WIDTH, u32::MAX, FilterType::Lanczos3)
    } else {
        dynamic
    };

    let mut webp_bytes = Vec::new();
    resized
        .write_to(&mut Cursor::new(&mut webp_bytes), ImageFormat::WebP)
        .ok()?;
    Some(webp_bytes)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use pdf_extract::content::{Content, Operation};
    use pdf_extract::{dictionary, Object, Stream};

    /// Builds a minimal multi-page PDF in memory where each string in `pages_text` becomes one page.
    pub(crate) fn build_test_pdf(pages_text: &[&str]) -> Vec<u8> {
        let mut doc = Document::with_version("1.5");
        let pages_id = doc.new_object_id();
        let font_id = doc.add_object(dictionary! {
            "Type" => "Font",
            "Subtype" => "Type1",
            "BaseFont" => "Helvetica",
            "Encoding" => "WinAnsiEncoding",
        });
        let resources_id = doc.add_object(dictionary! {
            "Font" => dictionary! {
                "F1" => font_id,
            },
        });

        let mut page_ids = Vec::with_capacity(pages_text.len());
        for text in pages_text {
            let mut ops = vec![
                Operation::new("BT", vec![]),
                Operation::new("Tf", vec!["F1".into(), 12.into()]),
                Operation::new("Td", vec![50.into(), 750.into()]),
            ];
            for line in text.lines() {
                ops.push(Operation::new("Tj", vec![Object::string_literal(line)]));
                ops.push(Operation::new("Td", vec![0.into(), (-16).into()]));
            }
            ops.push(Operation::new("ET", vec![]));

            let content = Content { operations: ops };
            let content_id = doc.add_object(Stream::new(dictionary! {}, content.encode().unwrap()));
            let page_id = doc.add_object(dictionary! {
                "Type" => "Page",
                "Parent" => pages_id,
                "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
                "Contents" => content_id,
                "Resources" => resources_id,
            });
            page_ids.push(Object::Reference(page_id));
        }

        doc.objects.insert(
            pages_id,
            Object::Dictionary(dictionary! {
                "Type" => "Pages",
                "Count" => page_ids.len() as i64,
                "Kids" => page_ids,
            }),
        );
        let catalog_id = doc.add_object(dictionary! {
            "Type" => "Catalog",
            "Pages" => pages_id,
        });
        doc.trailer.set("Root", catalog_id);

        let mut out = Vec::new();
        doc.save_to(&mut out).unwrap();
        out
    }

    #[test]
    fn is_pdf_bytes_checks_pdf_magic_header() {
        assert!(is_pdf_bytes(b"%PDF-1.4\n..."));
        assert!(is_pdf_bytes(b"%PDF-1.7"));
        assert!(!is_pdf_bytes(b"\xFF\xD8\xFF\xE0"));
        assert!(!is_pdf_bytes(b"\x89PNG\r\n\x1a\n"));
        assert!(!is_pdf_bytes(b""));
    }

    #[test]
    fn chunk_page_texts_skips_blank_pages_and_respects_max_chars() {
        let pages = vec![
            "   ".to_string(),
            "Receta 1: Tortilla de patatas con cebolla.".to_string(),
            "Receta 2: Gazpacho andaluz muy fresco.".to_string(),
            "Receta 3: Salmorejo cordobes tradicional.".to_string(),
        ];

        let chunks = chunk_page_texts(&pages, 75);
        assert_eq!(chunks.len(), 3);
        assert!(chunks[0].contains("--- Página 2 ---"));
        assert!(chunks[1].contains("--- Página 3 ---"));
        assert!(chunks[2].contains("--- Página 4 ---"));
    }

    #[tokio::test]
    async fn extract_pdf_content_extracts_text_from_multipage_pdf() {
        let pdf = build_test_pdf(&[
            "Tortilla de patatas\nIngredientes: 500 g patatas, 4 huevos, aceite de oliva.",
            "Gazpacho andaluz\nIngredientes: 1 kg tomates maduros, 1 pepino, ajo y pan.",
        ]);

        let extracted = extract_pdf_content(pdf).await.unwrap();
        match extracted {
            ExtractedPdfContent::TextChunks(chunks) => {
                assert_eq!(chunks.len(), 1);
                assert!(chunks[0].contains("Tortilla de patatas"));
                assert!(chunks[0].contains("Gazpacho andaluz"));
            }
            ExtractedPdfContent::PageImages(_) => panic!("expected TextChunks"),
        }
    }

    #[tokio::test]
    async fn extract_pdf_content_rejects_corrupted_pdf_bytes() {
        let err = extract_pdf_content(b"%PDF-1.4\ncorrupted-body".to_vec())
            .await
            .unwrap_err();
        assert!(matches!(err, AppError::BadRequest(_)));
    }
}
