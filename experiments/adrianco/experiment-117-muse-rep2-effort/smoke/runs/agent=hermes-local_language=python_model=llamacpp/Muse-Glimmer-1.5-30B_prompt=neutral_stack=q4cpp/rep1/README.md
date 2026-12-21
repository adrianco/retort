# Book API

A REST API for managing a book collection, built with the Python standard
library only (`http.server` + `sqlite3` — no third-party dependencies).
Data is persisted in a SQLite database file (`books.db` by default).

## Setup

Requires Python 3.9+. No dependencies to install for the server itself.

For tests, install pytest (already present in the provided venv):

    ./venv/bin/pip install -r requirements.txt
    # or: pip install -r requirements.txt

## Run

    python app.py

The API listens on `http://127.0.0.1:5000`. Override with environment
variables:

    PORT=8080 BOOKS_DB=./books.db python app.py

## Endpoints

| Method | Path           | Description                                    | Success |
|--------|----------------|------------------------------------------------|---------|
| GET    | /health        | Health check                                   | 200     |
| POST   | /books         | Create a book                                  | 201     |
| GET    | /books         | List books; optional `?author=` filter (case-insensitive substring) | 200 |
| GET    | /books/{id}    | Get a single book                              | 200     |
| PUT    | /books/{id}    | Replace a book (title and author required)     | 200     |
| DELETE | /books/{id}    | Delete a book                                  | 204     |

Book fields: `title` (required, non-empty string), `author` (required,
non-empty string), `year` (optional integer), `isbn` (optional string).
Requests that fail validation, or malformed JSON, return `400` with a JSON
`{"error": ...}` body. Unknown ids/routes return `404` JSON errors.

## Examples

    curl -X POST localhost:5000/books -H 'Content-Type: application/json' \
      -d '{"title":"1984","author":"George Orwell","year":1949,"isbn":"978-0451524935"}'

    curl 'localhost:5000/books?author=Orwell'
    curl localhost:5000/books/1
    curl -X PUT localhost:5000/books/1 -H 'Content-Type: application/json' \
      -d '{"title":"1984","author":"George Orwell","year":1949}'
    curl -X DELETE localhost:5000/books/1
    curl localhost:5000/health

## Tests

    ./venv/bin/python -m pytest -v
    # or: python -m pytest -v
