# Book API

A REST API for managing a book collection, built with **Python + Flask**,
with data stored in **SQLite**.

## Setup

Requires Python 3.10+.

```bash
python3 -m venv venv
source venv/bin/activate
pip install -r requirements.txt
```

## Run

```bash
python app.py
```

The API listens on `http://127.0.0.1:5000`. Data is stored in `books.db`
in the current directory (override with the `BOOKS_DB` environment
variable; override the port with `PORT`).

## Endpoints

| Method | Path         | Description                                        |
|--------|--------------|----------------------------------------------------|
| GET    | `/health`    | Health check — `{"status": "ok"}`                  |
| POST   | `/books`     | Create a book. `title` and `author` required; `year` (integer) and `isbn` (string) optional. Returns `201` with the created book. |
| GET    | `/books`     | List all books. Optional `?author=` filter (case-insensitive exact match). |
| GET    | `/books/{id}`| Get one book, or `404` if it does not exist.       |
| PUT    | `/books/{id}`| Replace a book (same validation as POST). Returns `200`, or `404`. |
| DELETE | `/books/{id}`| Delete a book. Returns `204` (no body), or `404`.  |

Invalid payloads (missing/empty `title` or `author`, non-integer `year`,
malformed JSON, ...) return `400` with a JSON `{"error": "..."}` body.

Example:

```bash
curl -X POST http://127.0.0.1:5000/books \
  -H 'Content-Type: application/json' \
  -d '{"title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "9780441172719"}'

curl 'http://127.0.0.1:5000/books?author=Frank%20Herbert'
```

## Tests

```bash
pytest -q
```

Tests use Flask's test client against a temporary SQLite database per
test, covering health, CRUD, author filtering, validation, and 404s.
