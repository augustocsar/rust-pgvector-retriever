use crate::AppState;
use crate::error::AppError;
use axum::Json;
use axum::extract::{Multipart, State};
use axum::http::StatusCode;
use fastembed::TextEmbedding;
use pgvector::Vector;
use serde::Serialize;
use std::sync::{Arc, Mutex};

const CHUNK_SIZE_CHARS: usize = 800;
const CHUNK_OVERLAP_CHARS: usize = 150;
const DEFAULT_COLLECTION: &str = "default";

#[derive(Serialize)]
pub struct IngestResponse {
    pub filename: String,
    pub collection: String,
    pub chunks_inserted: usize,
}

struct UploadedPdf {
    filename: String,
    collection: String,
    bytes: Vec<u8>,
}

pub async fn handle_ingest(
    State(state): State<AppState>,
    multipart: Multipart,
) -> Result<(StatusCode, Json<IngestResponse>), AppError> {
    let uploaded = parse_multipart(multipart).await?;
    let raw_text = extract_pdf_text(uploaded.bytes).await?;
    let chunks = split_into_chunks(&raw_text, CHUNK_SIZE_CHARS, CHUNK_OVERLAP_CHARS);

    if chunks.is_empty() {
        return Err(AppError::UnprocessableEntity(
            "PDF contains no extractable text".to_string(),
        ));
    }

    let embeddings = generate_passage_embeddings(Arc::clone(&state.embedder), &chunks).await?;

    if embeddings.len() != chunks.len() {
        return Err(AppError::Internal(
            "embedding count does not match chunk count".to_string(),
        ));
    }

    let chunks_inserted = insert_chunks(
        &state.db,
        &uploaded.collection,
        &uploaded.filename,
        &chunks,
        embeddings,
    )
    .await?;

    tracing::info!(
        filename = %uploaded.filename,
        collection = %uploaded.collection,
        chunks_inserted,
        "document ingested"
    );

    Ok((
        StatusCode::CREATED,
        Json(IngestResponse {
            filename: uploaded.filename,
            collection: uploaded.collection,
            chunks_inserted,
        }),
    ))
}

async fn parse_multipart(mut multipart: Multipart) -> Result<UploadedPdf, AppError> {
    let mut collection = DEFAULT_COLLECTION.to_string();
    let mut filename: Option<String> = None;
    let mut file_bytes: Option<Vec<u8>> = None;

    while let Some(field) = multipart.next_field().await? {
        match field.name() {
            Some("collection") => {
                let raw_collection = field.text().await?;
                let trimmed = raw_collection.trim();
                if !trimmed.is_empty() {
                    collection = trimmed.to_string();
                }
            }
            Some("file") => {
                filename = field.file_name().map(str::to_string);
                file_bytes = Some(field.bytes().await?.to_vec());
            }
            _ => {}
        }
    }

    let bytes = file_bytes
        .ok_or_else(|| AppError::BadRequest("Missing required field 'file'".to_string()))?;

    if bytes.is_empty() {
        return Err(AppError::BadRequest("Uploaded file is empty".to_string()));
    }

    let resolved_filename = filename
        .filter(|name| !name.trim().is_empty())
        .ok_or_else(|| AppError::BadRequest("Uploaded file must have a filename".to_string()))?;

    if !is_valid_pdf(&resolved_filename, &bytes) {
        return Err(AppError::BadRequest(
            "Uploaded file must be a valid PDF".to_string(),
        ));
    }

    Ok(UploadedPdf {
        filename: resolved_filename,
        collection,
        bytes,
    })
}

fn is_valid_pdf(filename: &str, bytes: &[u8]) -> bool {
    filename.to_ascii_lowercase().ends_with(".pdf") && bytes.starts_with(b"%PDF")
}

async fn extract_pdf_text(bytes: Vec<u8>) -> Result<String, AppError> {
    tokio::task::spawn_blocking(move || extract_pdf_text_blocking(&bytes)).await?
}

fn extract_pdf_text_blocking(bytes: &[u8]) -> Result<String, AppError> {
    let primary = std::panic::catch_unwind(|| pdf_extract::extract_text_from_mem(bytes));

    match primary {
        Ok(Ok(text)) if !text.trim().is_empty() => Ok(text),
        Ok(Ok(_)) => extract_with_lopdf_fallback(bytes),
        Ok(Err(error)) => {
            tracing::warn!(error = %error, "pdf-extract failed, falling back to lopdf");
            extract_with_lopdf_fallback(bytes)
        }
        Err(_) => {
            tracing::warn!("pdf-extract panicked during font parsing, falling back to lopdf");
            extract_with_lopdf_fallback(bytes)
        }
    }
}

fn extract_with_lopdf_fallback(bytes: &[u8]) -> Result<String, AppError> {
    let document = pdf_extract::Document::load_mem(bytes).map_err(|error| {
        AppError::UnprocessableEntity(format!("Failed to parse PDF document: {error}"))
    })?;

    let page_numbers: Vec<u32> = document.get_pages().keys().copied().collect();
    if page_numbers.is_empty() {
        return Err(AppError::UnprocessableEntity(
            "PDF contains no pages".to_string(),
        ));
    }

    let extracted: Vec<String> = document
        .extract_text_chunks(&page_numbers)
        .into_iter()
        .filter_map(Result::ok)
        .filter(|chunk| !chunk.trim().is_empty())
        .collect();

    Ok(extracted.join(" "))
}

async fn generate_passage_embeddings(
    embedder: Arc<Mutex<TextEmbedding>>,
    chunks: &[String],
) -> Result<Vec<Vec<f32>>, AppError> {
    let passages: Vec<String> = chunks
        .iter()
        .map(|chunk| format!("passage: {chunk}"))
        .collect();

    let embeddings = tokio::task::spawn_blocking(move || {
        let mut guard = embedder
            .lock()
            .map_err(|_| AppError::Internal("embedder mutex poisoned".to_string()))?;
        guard
            .embed(passages, None)
            .map_err(|error| AppError::Internal(error.to_string()))
    })
    .await??;

    Ok(embeddings)
}

async fn insert_chunks(
    pool: &sqlx::PgPool,
    collection: &str,
    filename: &str,
    chunks: &[String],
    embeddings: Vec<Vec<f32>>,
) -> Result<usize, AppError> {
    let mut transaction = pool.begin().await?;

    for (index, (content, embedding)) in chunks.iter().zip(embeddings).enumerate() {
        let chunk_index = i32::try_from(index)
            .map_err(|_| AppError::Internal("chunk index exceeds i32 range".to_string()))?;
        let vector = Vector::from(embedding);

        sqlx::query(
            "INSERT INTO document_chunks (collection, filename, chunk_index, content, embedding)
             VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(collection)
        .bind(filename)
        .bind(chunk_index)
        .bind(content)
        .bind(vector)
        .execute(&mut *transaction)
        .await?;
    }

    transaction.commit().await?;
    Ok(chunks.len())
}

fn split_into_chunks(text: &str, max_chars: usize, overlap_chars: usize) -> Vec<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.is_empty() {
        return Vec::new();
    }

    let word_lengths: Vec<usize> = words.iter().map(|word| word.chars().count()).collect();
    let mut chunks = Vec::new();
    let mut start = 0;

    while start < words.len() {
        let mut end = start;
        let mut current_len = 0;

        while end < words.len() {
            let word_len = word_lengths[end];
            let separator_len = usize::from(end > start);

            if end > start && current_len + separator_len + word_len > max_chars {
                break;
            }

            current_len += separator_len + word_len;
            end += 1;
        }

        chunks.push(words[start..end].join(" "));

        if end == words.len() {
            break;
        }

        let mut next_start = end;
        let mut overlap_len = 0;

        while next_start > start + 1 {
            let candidate = next_start - 1;
            let candidate_len = word_lengths[candidate];
            let separator_len = usize::from(next_start < end);

            if overlap_len + separator_len + candidate_len > overlap_chars {
                break;
            }

            overlap_len += separator_len + candidate_len;
            next_start = candidate;
        }

        start = next_start;
    }

    chunks
}

#[cfg(test)]
mod tests {
    use super::{is_valid_pdf, split_into_chunks};

    #[test]
    fn returns_empty_for_blank_text() {
        assert!(split_into_chunks("   \n\t  ", 800, 150).is_empty());
    }

    #[test]
    fn normalizes_whitespace_and_keeps_portuguese_accents() {
        let text = "Cláusula   8ª\n\nO prazo mínimo\tde rescisão é 30 dias.";
        let chunks = split_into_chunks(text, 800, 150);
        assert_eq!(
            chunks,
            vec!["Cláusula 8ª O prazo mínimo de rescisão é 30 dias."]
        );
    }

    #[test]
    fn splits_with_overlap_preserving_word_boundaries() {
        let text = "um dois tres quatro cinco seis sete oito nove dez onze doze";
        let chunks = split_into_chunks(text, 25, 10);
        assert!(chunks.len() >= 3);
        assert!(chunks.iter().all(|chunk| chunk.chars().count() <= 25));
        assert!(chunks[1].starts_with("quatro") || chunks[1].starts_with("cinco"));
    }

    #[test]
    fn validates_pdf_extension_and_magic_header() {
        assert!(is_valid_pdf("contrato.PDF", b"%PDF-1.7\n..."));
        assert!(!is_valid_pdf("notas.txt", b"%PDF-1.7\n..."));
        assert!(!is_valid_pdf("falso.pdf", b"not a pdf"));
    }
}
