# Book Collection REST API

A small REST service for managing a book collection. It uses only the Python
standard library (`http.server` + `sqlite3`), so it has **no runtime
dependencies**. pytest is needed only to run the tests.

## Requirements

- Python 3.10+

## Setup

```bash
python3 -m venv venv
source venv/bin/activate
pip install -r requirements-dev.txt   # only needed to run the tests
```

## Running

```bash
python -m bookstore                      # http://127.0.0.1:8000, data in ./books.db
python -m bookstore --host 0.0.0.0 --port 8080 --db /path/to/books.db
python -m bookstore --db :memory:        # throwaway in-memory database
```

You can also configure it with the environment variables `HOST`, `PORT` and `BOOKS_DB`.
The SQLite schema is created automatically on first start.

## Running the tests

```bash
python -m pytest                         # 60 tests
python -m pytest --cov=bookstore         # with coverage
```

## API

All responses are JSON (`Content-Type: application/json`), except `204 No Content`.

| Method | Path          | Description                                  | Success |
|--------|---------------|----------------------------------------------|---------|
| GET    | `/health`     | Health check (also checks the database)      | 200     |
| POST   | `/books`      | Create a book                                | 201     |
| GET    | `/books`      | List all books; optional `?author=` filter   | 200     |
| GET    | `/books/{id}` | Get one book                                 | 200     |
| PUT    | `/books/{id}` | Update a book                                | 200     |
| DELETE | `/books/{id}` | Delete a book                                | 204     |

### Book object

```json
{
  "id": 1,
  "title": "Dune",
  "author": "Frank Herbert",
  "year": 1965,
  "isbn": "978-0441013593",
  "created_at": "2026-12-24T06:45:14Z",
  "updated_at": "2026-12-24T06:45:14Z"
}
```

### Validation rules

| Field    | Rules                                                                          |
|----------|--------------------------------------------------------------------------------|
| `title`  | **required**, non-empty string (surrounding whitespace is trimmed), ≤ 500 chars |
| `author` | **required**, non-empty string (surrounding whitespace is trimmed), ≤ 500 chars |
| `year`   | optional integer between -9999 and 9999 (`null` allowed)                        |
| `isbn`   | optional string with 10 or 13 digits (ISBN-10 may end in `X`); hyphens and spaces allowed (`null` allowed) |

Unknown fields are ignored. `id` and the timestamps are set by the server.
Duplicate ISBNs are allowed, since a collection can hold more than one copy of a book.

### Behaviour notes

- **`?author=` filter**: matches the whole author name, ignoring case
  (`?author=frank%20herbert` matches `Frank Herbert`). An empty value means no filter.
- **PUT**: fields you send replace the stored values, and fields you leave out
  keep their current values. The result must still pass validation, so `title`
  and `author` can't be set to empty. To clear `year` or `isbn`, send `null`.
- **POST** returns a `Location: /books/{id}` header.
- IDs are never reused after a delete.

### Errors

```json
{"error": "Validation failed", "details": {"title": "title is required"}}
```

| Status | When                                                            |
|--------|-----------------------------------------------------------------|
| 400    | Validation failure, malformed JSON, missing body, or a body that isn't an object |
| 404    | Unknown book ID or unknown route                                |
| 405    | Method not supported on that path (includes an `Allow` header)  |
| 413    | Request body larger than 1 MiB                                  |
| 503    | Health check failed because the database is unavailable         |

### Examples

```bash
curl -i -X POST localhost:8000/books \
     -H 'Content-Type: application/json' \
     -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"978-0441013593"}'
curl localhost:8000/books
curl 'localhost:8000/books?author=Frank%20Herbert'
curl localhost:8000/books/1
curl -X PUT localhost:8000/books/1 -H 'Content-Type: application/json' -d '{"year":1966}'
curl -i -X DELETE localhost:8000/books/1
curl localhost:8000/health
```

## Project layout

```
bookstore/
  server.py      HTTP layer: routing, JSON handling, status codes, CLI entry point
  db.py          SQLite repository (thread-safe CRUD)
  validation.py  Payload validation and cleanup
  __main__.py    `python -m bookstore`
tests/
  conftest.py        Starts a real server on a random port with a temporary DB
  test_api.py        HTTP integration tests (every endpoint and error path)
  test_db.py         Repository unit tests
  test_validation.py Validation unit tests
```
