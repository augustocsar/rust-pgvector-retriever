mod db;
mod error;

use crate::error::AppError;
use axum::Router;
use fastembed::{EmbeddingModel, TextEmbedding, TextInitOptions};
use sqlx::PgPool;
use std::env;
use std::sync::{Arc, Mutex};
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub embedder: Arc<Mutex<TextEmbedding>>,
}

#[tokio::main]
async fn main() -> Result<(), AppError> {
    init_tracing();

    let database_url = env::var("DATABASE_URL").map_err(|_| {
        AppError::Internal("DATABASE_URL environment variable is not set".to_string())
    })?;
    let port = env::var("PORT").unwrap_or_else(|_| "8000".to_string());

    tracing::info!("connecting to PostgreSQL");
    let pool = db::create_pool(&database_url).await?;

    tracing::info!("initializing pgvector schema");
    db::initialize_schema(&pool).await?;

    tracing::info!("loading MultilingualE5Small embedding model");
    let embedder = load_embedder().await?;

    let state = AppState {
        db: pool,
        embedder: Arc::new(Mutex::new(embedder)),
    };

    let app = Router::new().with_state(state);
    let address = format!("0.0.0.0:{port}");
    let listener = TcpListener::bind(&address).await?;

    tracing::info!(%address, "server listening");
    axum::serve(listener, app).await?;

    Ok(())
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("lab_rust=info,sqlx=warn"));

    tracing_subscriber::fmt().with_env_filter(filter).init();
}

async fn load_embedder() -> Result<TextEmbedding, AppError> {
    let embedder = tokio::task::spawn_blocking(|| {
        let options = TextInitOptions::new(EmbeddingModel::MultilingualE5Small)
            .with_show_download_progress(true);
        TextEmbedding::try_new(options)
    })
    .await?
    .map_err(|error| AppError::Internal(error.to_string()))?;

    Ok(embedder)
}
