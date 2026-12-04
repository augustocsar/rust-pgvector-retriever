# MEMORY.md — Registro de Decisões Técnicas

- **[2026-12-04] Escolha do Modelo de Embeddings:** Optamos por `EmbeddingModel::MultilingualE5Small` via `fastembed` (ONNX local) em vez de `AllMiniLML6V2` para garantir alta precisão semântica em documentos em Português (PT-BR), mantendo vetor de 384 dimensões e baixo consumo de RAM (~200 MB).
- **[2026-12-04] Banco Vetorial:** PostgreSQL 17 com extensão `pgvector` containerizado junto com a API via Docker Compose, utilizando índice `HNSW` com métrica de distância de cosseno (`vector_cosine_ops`).
- **[2026-12-04] Escopo do Serviço:** O serviço atua exclusivamente como motor de ingestão e recuperação (Retrieval Engine), sem acoplamento com LLMs geradoras, permitindo integração agnóstica com agentes em Python, TypeScript ou CLI.
- **[2026-12-04] `Arc<Mutex<TextEmbedding>>` e `sqlx 0.9`:** No `fastembed` 7.x, o método `TextEmbedding::embed` exige `&mut self` devido à sessão ONNX interna; por isso o embedder é compartilhado no `AppState` via `Arc<std::sync::Mutex<TextEmbedding>>` e bloqueado apenas dentro de `tokio::task::spawn_blocking`. Além disso, `sqlx` foi fixado em `0.9` para alinhar exatamente com o `pgvector 0.4.2`.
