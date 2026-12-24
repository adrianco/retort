# Book Collection API

A small REST API for managing books, built with Flask and SQLite.

## Setup

Requires Python 3.10+.

```sh
python3 -m venv venv
source venv/bin/activate
pip install -r requirements-dev.txt   # or requirements.txt to run only
```

## Run

```sh
python app.py
```

The server listens on http://127.0.0.1:8000 and creates the database on first
start. Configure it with environment variables:

| Variable   | Default     | Purpose              |
|------------|-------------|----------------------|
| `HOST`     | `127.0.0.1` | Address to bind      |
| `PORT`     | `8000`      | Port to bind         |
| `BOOKS_DB` | `books.db`  | SQLite database file |

`python app.py` uses Flask's development server. For production, use a WSGI
server, e.g. `gunicorn 'app:create_app()'`.

## Test

```sh
python -m pytest
```

## Endpoints

| Method | Path          | Success | Errors        |
|--------|---------------|---------|---------------|
| GET    | `/health`     | 200     | 503           |
| POST   | `/books`      | 201     | 400, 415      |
| GET    | `/books`      | 200     |               |
| GET    | `/books/{id}` | 200     | 404           |
| PUT    | `/books/{id}` | 200     | 400, 404, 415 |
| DELETE | `/books/{id}` | 204     | 404           |

Book fields:

| Field    | Type    | Rules                   |
|----------|---------|-------------------------|
| `title`  | string  | required, not blank     |
| `author` | string  | required, not blank     |
| `year`   | integer | optional, 0–9999        |
| `isbn`   | string  | optional, format not checked, duplicates allowed |

- `GET /books?author=herbert` matches any part of the author's name, ignoring case.
- `PUT` replaces the whole book: `title` and `author` are required, and an
  omitted `year` or `isbn` is set to `null`.
- Errors are JSON: `{"error": "..."}`, plus a per-field `details` object when
  validation fails.

## Example

```sh
curl -X POST http://127.0.0.1:8000/books \
  -H 'Content-Type: application/json' \
  -d '{"title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "9780441013593"}'

curl 'http://127.0.0.1:8000/books?author=herbert'
```
