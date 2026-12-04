# SPEC.md — Especificação Funcional e Contratos da API

## 1. Regras de Processamento
- **Chunking:** Divisão por caracteres/palavras respeitando limites aproximados de **800 caracteres** por chunk com **150 caracteres** de sobreposição (*overlap*), removendo quebras de linha excessivas e espaços duplicados.
- **Isolamento:** Toda ingestão e busca exige uma `collection` (ex: `"geral"`, `"normas"`, `"docs_projeto"`), garantindo multi-tenancy lógico no mesmo banco.
- **Modelo Vetorial:** `MultilingualE5Small` (384 dimensões, otimizado para Português e Inglês).

## 2. Endpoints

### `GET /health`
Verifica se a API e o pool do PostgreSQL estão operacionais.

- **Response `200 OK`:**
  ```json
  { "status": "ok", "database": "connected" }
  ```

### `POST /ingest`

Recebe um arquivo PDF, processa e persiste os vetores no PostgreSQL.

- **Content-Type:** `multipart/form-data`
- **Campos:**
  - `file` (obrigatório): Arquivo binário `.pdf`.
  - `collection` (opcional, default `"default"`): String identificadora do namespace.
- **Response `201 Created`:**

  ```json
  {
    "filename": "contrato.pdf",
    "collection": "juridico",
    "chunks_inserted": 14
  }
  ```

- **Erros:** `400 Bad Request` (arquivo ausente, vazio ou não-PDF), `422 Unprocessable Entity` (PDF sem texto extraível/imagem pura), `500 Internal Server Error`.

### `POST /search`

Realiza busca semântica por similaridade de cosseno dentro de uma `collection`.

- **Content-Type:** `application/json`
- **Request Body:**

  ```json
  {
    "query": "Qual o prazo de rescisão do contrato?",
    "collection": "juridico",
    "top_k": 5
  }
  ```

  *(Nota: `collection` assume `"default"` se omitido; `top_k` assume `5` se omitido, limitado ao máximo de `20`).*

- **Response `200 OK`:**

  ```json
  {
    "query": "Qual o prazo de rescisão do contrato?",
    "collection": "juridico",
    "results": [
      {
        "id": "550e8400-e29b-41d4-a716-446655440000",
        "filename": "contrato.pdf",
        "chunk_index": 3,
        "content": "Cláusula 8ª - O prazo mínimo de aviso prévio para rescisão...",
        "score": 0.8742
      }
    ]
  }
  ```
