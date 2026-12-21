# Book Collection REST API

Python + Flask REST API managing a book collection, persisted in SQLite
(stdlib `sqlite3`, database file defaults to `books.db`).

## Setup

```sh
python3 -m venv venv
source venv/bin/activate
pip install -r requirements.txt
```

## Run

```sh
python app.py
# API at http://127.0.0.1:5000
# Override: PORT=8080 BOOKS_DB=/path/to/books.db python app.py
```

## Test

```sh
pytest -q
```

## Endpoints

| Method | Path | Description |
|--------|------|-------------|
| GET | `/health` | `{"status": "ok"}` |
| POST | `/books` | Create a book. Body: `title`, `author` (required, non-empty strings), optional `year` (integer) and `isbn` (string). Returns `201` with the created book, `400` on validation errors. |
| GET | `/books` | List all books; optional `?author=` filter (case-insensitive match). |
| GET | `/books/{id}` | Get one book; `404` if missing. |
| PUT | `/books/{id}` | Update a book (full or partial; merged record is validated). `404` if missing, `400` on validation errors. |
| DELETE | `/books/{id}` | Delete a book; `204` on success, `404` if missing. |

Example:

```sh
curl -X POST localhost:5000/books -H 'Content-Type: application/json' \
  -d '{"title": "The Hobbit", "author": "J.R.R. Tolkien", "year": 1937, "isbn": "978-0-345-33401-8"}'
curl 'localhost:5000/books?author=Tolkien'
```

## Layout

- `app.py` — app factory `create_app(db_path)` (tests use isolated temp DBs), routes, validation, SQLite schema.
- `test_app.py` — integration tests via Flask's test client (8 tests).
- `requirements.txt` — Flask + pytest.
