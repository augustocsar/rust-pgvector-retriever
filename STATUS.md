# STATUS.md — Progresso da Implementação

## Fase 1: Setup e Infraestrutura
- [x] Inicialização do projeto Cargo (`lab_rust`)
- [x] Definição da arquitetura e contratos (`AGENTS.md`, `ARCHITECTURE.md`, `SPEC.md`)
- [x] Configuração do `Cargo.toml` com dependências definitivas
- [x] Criação do `docker-compose.yml` e `Dockerfile` (multi-stage)

## Fase 2: Core e Banco de Dados
- [x] Implementação de `src/error.rs` (`AppError`)
- [x] Implementação de `src/db.rs` (pool `sqlx` + migrations automáticas `pgvector`)
- [x] Inicialização do `TextEmbedding` (`MultilingualE5Small`) no `src/main.rs`

## Fase 3: Slices de Funcionalidade
- [x] Rota `GET /health`
- [x] Rota `POST /ingest` (leitura PDF, chunking com overlap, batch embedding, insert SQL)
- [x] Rota `POST /search` (embedding da query, busca `<=>`, retorno ranqueado)

## Fase 4: Validação
- [x] Validação sem warnings com `cargo clippy`
- [ ] Teste end-to-end subindo `docker compose up --build` e ingerindo PDF real
