use crate::AppState;
use crate::error::AppError;
use axum::Json;
use axum::extract::State;
use fastembed::TextEmbedding;
use pgvector::Vector;
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use sqlx::types::Uuid;
use std::sync::{Arc, Mutex};

const DEFAULT_COLLECTION: &str = "default";
const DEFAULT_TOP_K: i64 = 5;
const MAX_TOP_K: i64 = 20;

#[derive(Deserialize)]
pub struct SearchRequest {
    pub query: String,
    #[serde(default = "default_collection")]
    pub collection: String,
    #[serde(default = "default_top_k")]
    pub top_k: i64,
}

#[derive(Serialize)]
pub struct SearchResponse {
    pub query: String,
    pub collection: String,
    pub results: Vec<SearchResultItem>,
}

#[derive(Serialize)]
pub struct SearchResultItem {
    pub id: String,
    pub filename: String,
    pub chunk_index: i32,
    pub content: String,
    pub score: f64,
}

#[derive(FromRow)]
struct SearchRow {
    id: Uuid,
    filename: String,
    chunk_index: i32,
    content: String,
    score: f64,
}

fn default_collection() -> String {
    DEFAULT_COLLECTION.to_string()
}

fn default_top_k() -> i64 {
    DEFAULT_TOP_K
}

pub async fn handle_search(
    State(state): State<AppState>,
    Json(payload): Json<SearchRequest>,
) -> Result<Json<SearchResponse>, AppError> {
    let query = payload.query.trim().to_string();
    if query.is_empty() {
        return Err(AppError::BadRequest("Query must not be empty".to_string()));
    }

    let collection = normalize_collection(&payload.collection);
    let top_k = payload.top_k.clamp(1, MAX_TOP_K);

    let query_vector = generate_query_embedding(Arc::clone(&state.embedder), query.clone()).await?;
    let rows = query_similar_chunks(&state.db, query_vector, &collection, top_k).await?;

    let results = rows
        .into_iter()
        .map(|row| SearchResultItem {
            id: row.id.to_string(),
            filename: row.filename,
            chunk_index: row.chunk_index,
            content: row.content,
            score: row.score,
        })
        .collect();

    Ok(Json(SearchResponse {
        query,
        collection,
        results,
    }))
}

fn normalize_collection(collection: &str) -> String {
    let trimmed = collection.trim();
    if trimmed.is_empty() {
        DEFAULT_COLLECTION.to_string()
    } else {
        trimmed.to_string()
    }
}

async fn generate_query_embedding(
    embedder: Arc<Mutex<TextEmbedding>>,
    query: String,
) -> Result<Vector, AppError> {
    let prefixed_query = format!("query: {query}");

    let embedding = tokio::task::spawn_blocking(move || {
        let mut guard = embedder
            .lock()
            .map_err(|_| AppError::Internal("embedder mutex poisoned".to_string()))?;
        let embeddings = guard
            .embed(vec![prefixed_query], None)
            .map_err(|error| AppError::Internal(error.to_string()))?;

        embeddings.into_iter().next().ok_or_else(|| {
            AppError::Internal("embedding generation returned no vector".to_string())
        })
    })
    .await??;

    Ok(Vector::from(embedding))
}

async fn query_similar_chunks(
    pool: &sqlx::PgPool,
    query_vector: Vector,
    collection: &str,
    top_k: i64,
) -> Result<Vec<SearchRow>, AppError> {
    let rows = sqlx::query_as::<_, SearchRow>(
        "SELECT
            id,
            filename,
            chunk_index,
            content,
            (1.0 - (embedding <=> $1))::FLOAT8 AS score
         FROM document_chunks
         WHERE collection = $2
         ORDER BY embedding <=> $1
         LIMIT $3",
    )
    .bind(query_vector)
    .bind(collection)
    .bind(top_k)
    .fetch_all(pool)
    .await?;

    Ok(rows)
}

#[cfg(test)]
mod tests {
    use super::normalize_collection;

    #[test]
    fn normalizes_blank_collection_to_default() {
        assert_eq!(normalize_collection("   "), "default");
        assert_eq!(normalize_collection(" juridico "), "juridico");
    }
}
