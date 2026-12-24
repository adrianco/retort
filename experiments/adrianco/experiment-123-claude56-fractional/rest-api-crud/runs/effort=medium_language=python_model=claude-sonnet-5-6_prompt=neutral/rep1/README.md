# Book Collection API

A REST API for managing books, using Python's standard library (`http.server`) and SQLite.

## Setup

Requires Python 3.9 or later. The service has no third-party dependencies.

```sh
python3 -m venv venv
source venv/bin/activate
pip install pytest        # only needed to run the tests
```

## Run

```sh
python app.py
```

The server listens on `http://127.0.0.1:8000`. Configure it with environment variables:

| Variable   | Default     | Meaning              |
|------------|-------------|----------------------|
| `HOST`     | `127.0.0.1` | Interface to bind to |
| `PORT`     | `8000`      | Port to listen on    |
| `BOOKS_DB` | `books.db`  | SQLite database file |

## Test

```sh
python -m pytest
```

## API

| Method | Path          | Success | Description |
|--------|---------------|---------|-------------|
| GET    | `/health`     | 200     | Health check, including database access |
| POST   | `/books`      | 201     | Create a book |
| GET    | `/books`      | 200     | List books; `?author=` filters |
| GET    | `/books/{id}` | 200     | Get one book |
| PUT    | `/books/{id}` | 200     | Replace a book |
| DELETE | `/books/{id}` | 204     | Delete a book (empty response) |

### Book fields

| Field    | Type    | Rules |
|----------|---------|-------|
| `title`  | string  | Required, not blank; surrounding whitespace is trimmed |
| `author` | string  | Required, not blank; surrounding whitespace is trimmed |
| `year`   | integer | Optional, -9999 to 9999 |
| `isbn`   | string  | Optional; format and uniqueness are not checked |

- `PUT` replaces the whole book: `title` and `author` are required, and an omitted `year` or `isbn` becomes `null`.
- The author filter matches the whole name, ignoring case for ASCII letters only.
- Errors are returned as `{"error": "..."}` with status 400, 404, 405, 413, 500 or 501. A failed health check returns 503.

### Example

```sh
curl -i -X POST http://127.0.0.1:8000/books \
  -H 'Content-Type: application/json' \
  -d '{"title":"Dune","author":"Frank Herbert","year":1965,"isbn":"9780441172719"}'

curl 'http://127.0.0.1:8000/books?author=Frank%20Herbert'
```

This uses `http.server`, which is suited to local use and demos rather than exposure to the public internet.
