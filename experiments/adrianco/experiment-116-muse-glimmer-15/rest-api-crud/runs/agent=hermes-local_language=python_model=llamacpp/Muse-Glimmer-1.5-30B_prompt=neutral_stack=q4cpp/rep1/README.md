# Book API

REST API for managing a book collection, backed by SQLite.

Built with the Python standard library only (`http.server` + `sqlite3`) —
no third-party dependencies to install.

## Setup

Requires Python 3.10+.

```bash
# Optional: use a virtualenv
python3 -m venv venv
source venv/bin/activate
```

No `pip install` step is needed for the server. `pytest` is only needed
for the tests (it is pre-installed in this workspace's `venv`).

## Run

```bash
python3 app.py
```

Listens on `http://127.0.0.1:8000` by default, storing data in `books.db`
in the current directory. Override with environment variables:

```bash
PORT=8080 BOOKS_DB=data/books.db python3 app.py
```

## Endpoints

| Method | Path | Description |
|---|---|---|
| GET | `/health` | Health check — `{"status": "ok"}` |
| POST | `/books` | Create a book. `title` and `author` are required; `year` and `isbn` are optional. Returns `201`. |
| GET | `/books` | List all books. Optional `?author=` filter (case-insensitive substring match). |
| GET | `/books/{id}` | Get one book by ID. Returns `404` if not found. |
| PUT | `/books/{id}` | Replace a book (`title` and `author` required). Returns `404` if not found. |
| DELETE | `/books/{id}` | Delete a book. Returns `204` on success, `404` if not found. |

Invalid input (missing/blank `title` or `author`, malformed JSON, a
non-integer `year`) returns `400` with a JSON `{"error": "..."}` body.

Example:

```bash
curl -X POST localhost:8000/books -H 'Content-Type: application/json' \
  -d '{"title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "9780441172719"}'

curl 'localhost:8000/books?author=Herbert'
```

## Tests

```bash
python3 -m pytest -q
```

18 integration tests exercise the HTTP API end-to-end against a real
server on an ephemeral port with a temporary SQLite file.

## Layout

- `app.py` — server, routing, validation, and the `BookStore` SQLite layer
- `tests/test_api.py` — integration tests
