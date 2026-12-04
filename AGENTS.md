# AGENTS.md — Regras de Desenvolvimento e Arquitetura

Este arquivo define as diretrizes obrigatórias para agentes de IA atuando neste repositório.

## 1. Stack e Crates Permitidas
- **Linguagem:** Rust (Edition 2024).
- **Web Framework:** `axum` + `tokio` (com feature `full`).
- **Extração de PDF:** `pdf-extract`.
- **Embeddings Locais:** `fastembed` (modelo `EmbeddingModel::MultilingualE5Small`, 384 dimensões).
- **Banco de Dados:** `sqlx` (runtime `tokio`, `postgres`, `uuid`, `chrono`) + `pgvector`.
- **Serialização:** `serde` + `serde_json`.
- **Logs/Observabilidade:** `tracing` + `tracing-subscriber`.
- **Regra:** Não adicione crates externas fora desta lista sem aprovação prévia ou justificativa técnica clara no `MEMORY.md`.

## 2. Arquitetura (Vertical Slice)
Organize o código por funcionalidade de negócio, evitando camadas horizontais genéricas espalhadas (`controllers/`, `services/`, `repositories/`):

```text
src/
├── main.rs              # Bootstrap: carrega env, pool do Postgres, modelo FastEmbed e sobe o Axum
├── db.rs                # Conexão, criação automática da extensão vector, tabelas e índices
├── error.rs             # Tipo unificado AppError implementando axum::response::IntoResponse
└── features/
    ├── mod.rs
    ├── ingest.rs        # Slice completo: Multipart PDF -> Chunking -> Embedding -> Insert pgvector
    └── search.rs        # Slice completo: JSON Query -> Embedding -> Cosine Search pgvector
```

## 3. Padrões de Código Rust

- **Zero comentários inline:** O código deve ser autoexplicativo através de nomes claros de funções, structs e tipos. Não insira comentários `//` dentro das funções.
- **Tratamento de Erros:** Proibido o uso de `.unwrap()` ou `.expect()` em rotas ou fluxos de requisição. Propague erros usando o operador `?` convertendo para `AppError`.
- **Bloqueio de CPU (Importante):** A geração de embeddings via `fastembed` e a extração de PDF são operações *CPU-bound*. Sempre execute-as dentro de `tokio::task::spawn_blocking` para não travar o *event loop* assíncrono do Axum.
- **Prefixos E5:** Ao usar `MultilingualE5Small`, sempre prefixe os textos dos chunks com `"passage: "` antes de vetorizar e a query de busca com `"query: "`.

## 4. Fluxo de Verificação Obrigatório

Antes de considerar qualquer tarefa concluída:

1. Rode `cargo check` para validar tipos e regras de *borrow checker*.
2. Rode `cargo clippy -- -D warnings` para garantir zero warnings de lint.
3. Rode `cargo fmt --check` (ou `cargo fmt`) para manter a formatação padrão.
