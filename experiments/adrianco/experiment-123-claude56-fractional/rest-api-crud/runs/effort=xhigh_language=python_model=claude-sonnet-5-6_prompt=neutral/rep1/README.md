# Book Collection API

A REST API for managing a book collection, written with the Python standard
library only (WSGI + `sqlite3`). There is nothing to install to run it.

## Setup and run

Tested with Python 3.13.

```bash
python3 server.py
```

The server listens on <http://127.0.0.1:8000> and creates `books.db` in the
current directory.

| Option   | Environment variable | Default     |
|----------|----------------------|-------------|
| `--host` | `HOST`               | `127.0.0.1` |
| `--port` | `PORT`               | `8000`      |
| `--db`   | `BOOKS_DB`           | `books.db`  |

## Run the tests

```bash
python3 -m venv venv
venv/bin/pip install -r requirements-dev.txt
venv/bin/python -m pytest
```

## API

| Method   | Path          | Success            | Errors        |
|----------|---------------|--------------------|---------------|
| `GET`    | `/health`     | 200                | 503           |
| `POST`   | `/books`      | 201 + `Location`   | 400, 413      |
| `GET`    | `/books`      | 200, array         |               |
| `GET`    | `/books/{id}` | 200                | 404           |
| `PUT`    | `/books/{id}` | 200                | 400, 404, 413 |
| `DELETE` | `/books/{id}` | 204, empty body    | 404           |

Unknown paths return 404, unsupported methods 405 (with an `Allow` header), and
unexpected failures 500. All response bodies are JSON.

### Book fields

| Field    | Type    | Rules                                  |
|----------|---------|----------------------------------------|
| `id`     | integer | Assigned by the server, never reused   |
| `title`  | string  | Required, not blank                    |
| `author` | string  | Required, not blank                    |
| `year`   | integer | Optional, 0 to 9999                    |
| `isbn`   | string  | Optional; format and uniqueness are not checked |

- Surrounding whitespace is trimmed from strings. Unknown fields are ignored.
- `PUT` replaces the whole book: send `title` and `author` every time, and any
  optional field you leave out becomes `null`.
- `?author=` matches the whole author name, ignoring case.

### Errors

```json
{"error": "Validation failed", "details": {"author": "is required"}}
```

### Examples

```bash
curl -i -X POST http://127.0.0.1:8000/books \
  -H 'Content-Type: application/json' \
  -d '{"title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "9780441013593"}'

curl http://127.0.0.1:8000/books
curl 'http://127.0.0.1:8000/books?author=Frank%20Herbert'
curl http://127.0.0.1:8000/books/1

curl -X PUT http://127.0.0.1:8000/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"title": "Dune", "author": "Frank Herbert", "year": 1966}'

curl -i -X DELETE http://127.0.0.1:8000/books/1
curl http://127.0.0.1:8000/health
```

## Project layout

| File            | Contents                                |
|-----------------|-----------------------------------------|
| `app.py`        | WSGI application: routing and responses |
| `db.py`         | SQLite storage                          |
| `validation.py` | Input validation                        |
| `server.py`     | Threaded HTTP server entry point        |
| `test_app.py`   | Unit and integration tests              |

## Deployment note

`server.py` uses `wsgiref`, which is meant for development and light local use.
The service has no authentication, so keep it on localhost or put it behind a
proxy that provides it. `app.create_app()` returns a standard WSGI application,
so a production WSGI server can host it instead.
