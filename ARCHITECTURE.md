# ARCHITECTURE.md — Visão Técnica do Sistema

## 1. Visão Geral
Microsserviço *headless* de ingestão documental e busca semântica (Retrieval Engine), projetado para ser consumido via HTTP REST por agentes de IA externos (Python, TypeScript, CLI).

## 2. Fluxo de Dados

```text
[Cliente / Agente IA]
       │
       ├── POST /ingest (PDF + collection)
       │      └──> Extrai texto (RAM) ──> Chunking (overlap) ──> FastEmbed ("passage: ") ──> Postgres (pgvector)
       │
       └── POST /search (query + collection)
              └──> FastEmbed ("query: ") ──> Busca Cosseno (<=>) no Postgres ──> Top-K Chunks (JSON)
```

## 3. Infraestrutura Docker

O ambiente completo é orquestrado via `docker-compose.yml` com dois serviços isolados:

- **`db` (`pgvector/pgvector:pg17`):** Banco relacional + extensão vetorial persistido no volume `pgdata`.
- **`api` (Multi-stage Rust build):** Imagem final baseada em `debian:trixie-slim` contendo o binário compilado em `--release` e o cache do modelo ONNX persistido no volume `model_cache`.

## 4. Schema do Banco de Dados

Executado automaticamente na inicialização da API (`src/db.rs`):

```sql
CREATE EXTENSION IF NOT EXISTS vector;

CREATE TABLE IF NOT EXISTS document_chunks (
    id UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    collection TEXT NOT NULL,
    filename TEXT NOT NULL,
    chunk_index INT NOT NULL,
    content TEXT NOT NULL,
    embedding vector(384) NOT NULL,
    created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
);

CREATE INDEX IF NOT EXISTS idx_chunks_collection ON document_chunks (collection);
CREATE INDEX IF NOT EXISTS idx_chunks_embedding ON document_chunks USING hnsw (embedding vector_cosine_ops);
```

## 5. Estado Compartilhado (AppState)

Injetado nas rotas do Axum via `axum::extract::State`:

- `db: sqlx::PgPool`
- `embedder: Arc<Mutex<fastembed::TextEmbedding>>` (thread-safe para chamadas concorrentes via `spawn_blocking`).
