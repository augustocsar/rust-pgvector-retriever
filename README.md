# RAG Retrieval Engine (Rust + pgvector)

Microsserviço de alta performance para ingestão de documentos PDF, geração local de embeddings multilíngues e busca semântica via PostgreSQL (`pgvector`).

## Como Executar

Suba a API e o banco vetorial juntos via Docker:

```bash
docker compose up --build -d
```

A API estará disponível em `http://localhost:8000`. *(Na primeira inicialização, o modelo ONNX de ~120 MB será baixado automaticamente para o volume `model_cache`).*

## Exemplos de Uso

### 1. Verificar saúde do serviço

```bash
curl http://localhost:8000/health
```

### 2. Ingerir um PDF (`POST /ingest`)

```bash
curl -X POST http://localhost:8000/ingest \\
  -F "collection=estudos" \\
  -F "file=@./documento.pdf"
```

### 3. Buscar contexto semântico (`POST /search`)

```bash
curl -X POST http://localhost:8000/search \\
  -H "Content-Type: application/json" \\
  -d '{
    "query": "Como funciona a arquitetura do sistema?",
    "collection": "estudos",
    "top_k": 3
  }'
```
