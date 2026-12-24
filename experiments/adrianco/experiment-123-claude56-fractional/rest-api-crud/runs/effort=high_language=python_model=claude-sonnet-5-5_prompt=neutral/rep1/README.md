# Book Collection REST API

A small REST API for managing books, written in Python using only the standard
library (WSGI via `wsgiref`, `sqlite3`). No third-party runtime dependencies.

## Setup

Requires Python 3.9+.

```bash
python3 -m venv venv && source venv/bin/activate
pip install pytest        # only needed to run the tests
```

## Run

```bash
python books_api.py
```

Environment variables: `HOST` (default `127.0.0.1`), `PORT` (default `8000`),
`BOOKS_DB` (SQLite file, default `books.db`).

## Endpoints

| Method | Path           | Description                                   | Success |
|--------|----------------|-----------------------------------------------|---------|
| GET    | `/health`      | Health check → `{"status":"ok"}`              | 200     |
| POST   | `/books`       | Create a book                                 | 201     |
| GET    | `/books`       | List books; optional `?author=` filter (exact, case-insensitive) | 200 |
| GET    | `/books/{id}`  | Get one book                                  | 200     |
| PUT    | `/books/{id}`  | Replace a book (`title`, `author` required)   | 200     |
| DELETE | `/books/{id}`  | Delete a book                                 | 204     |

Book fields: `title` (required string), `author` (required string),
`year` (optional integer), `isbn` (optional string). `id` is assigned by the server.

Errors are JSON `{"error": "...", "details": {...}}` with status 400 (malformed
JSON / non-object body), 404 (unknown book/route), 405, 413, or 422 (validation).

## Example

```bash
curl -X POST localhost:8000/books -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441013593"}'
curl 'localhost:8000/books?author=Frank%20Herbert'
curl -X PUT localhost:8000/books/1 -d '{"title":"Dune","author":"Frank Herbert","year":1966}'
curl -X DELETE localhost:8000/books/1
```

## Tests

```bash
python -m pytest -v
```
