# Book Collection REST API

A small REST service for managing a book collection, built with **Flask** and
persisted in **SQLite**.

## Requirements

- Python 3.9+
- Flask (installed via `requirements.txt`)

## Setup

```bash
# 1. (Optional) create and activate a virtual environment
python3 -m venv venv
source venv/bin/activate

# 2. Install dependencies
pip install -r requirements.txt
```

## Run

```bash
python app.py
```

The API starts on `http://127.0.0.1:5000` by default. Configuration is done
through environment variables:

| Variable      | Default (relative to this directory) | Purpose                |
|---------------|--------------------------------------|------------------------|
| `BOOK_API_DB` | `books.db`                           | SQLite database path   |
| `PORT`        | `5000`                               | HTTP port              |
| `HOST`        | `127.0.0.1`                          | Bind address           |

Example:

```bash
BOOK_API_DB=/tmp/books.db PORT=8080 python app.py
```

The database schema is created automatically on first run.

## Endpoints

| Method | Path            | Description                              |
|--------|-----------------|------------------------------------------|
| GET    | `/health`       | Health check                            |
| POST   | `/books`        | Create a book                           |
| GET    | `/books`        | List all books (`?author=` to filter)   |
| GET    | `/books/{id}`   | Get a single book                       |
| PUT    | `/books/{id}`   | Update a book (partial or full)         |
| DELETE | `/books/{id}`   | Delete a book                           |

### Book fields

| Field  | Type    | Required | Notes                                  |
|--------|---------|----------|----------------------------------------|
| title  | string  | yes      | trimmed; must be non-empty             |
| author | string  | yes      | trimmed; must be non-empty             |
| year   | integer | no       | numeric strings are coerced to int     |
| isbn   | string  | no       | numbers are coerced to string          |

### Status codes

- `200 OK` — successful read/update
- `201 Created` — book created (response includes a `Location` header)
- `204 No Content` — book deleted
- `400 Bad Request` — validation error or malformed JSON
- `404 Not Found` — book or route does not exist
- `405 Method Not Allowed` — wrong HTTP verb

All responses (including errors) are JSON.

## Examples

```bash
# Health
curl http://127.0.0.1:5000/health

# Create
curl -X POST http://127.0.0.1:5000/books \
  -H 'Content-Type: application/json' \
  -d '{"title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "978-0441013593"}'

# List all / filter by author
curl http://127.0.0.1:5000/books
curl 'http://127.0.0.1:5000/books?author=Frank%20Herbert'

# Get one
curl http://127.0.0.1:5000/books/1

# Update (partial)
curl -X PUT http://127.0.0.1:5000/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"year": 1990}'

# Delete
curl -X DELETE http://127.0.0.1:5000/books/1
```

## Tests

```bash
pytest test_app.py -v
```

The suite covers every endpoint, input validation, the author filter,
error/status-code behaviour, and a full CRUD lifecycle. Tests run against a
temporary SQLite database, so they never touch `books.db`.

## Project layout

```
app.py          # Flask application (factory: create_app)
test_app.py     # pytest integration + unit tests
requirements.txt
README.md
```