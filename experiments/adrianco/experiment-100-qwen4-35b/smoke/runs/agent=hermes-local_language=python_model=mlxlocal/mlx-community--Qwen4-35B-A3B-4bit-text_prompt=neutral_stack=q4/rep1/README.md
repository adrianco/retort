# Book API

A REST API service for managing a book collection, built with **Flask** and
**SQLite**. It exposes endpoints to create, list (with an author filter),
retrieve, update, and delete books, plus a health check.

## Features

- Full CRUD over a `books` collection stored in SQLite
- `?author=` query filter on the list endpoint (exact match)
- Input validation: `title` and `author` are required; `year` and `isbn` are optional
- JSON responses with appropriate HTTP status codes for every outcome
- Health check endpoint at `GET /health`

## Requirements

- Python 3.10+ (developed and tested on Python 3.13)

## Setup

Create a virtual environment and install the dependencies:

```bash
python3 -m venv venv
source venv/bin/activate        # on Windows: venv\Scripts\activate
pip install -r requirements.txt
```

To also run the tests, install the dev dependencies:

```bash
pip install -r requirements-dev.txt
```

## Run

Start the server with the entry point:

```bash
python run.py
```

The service listens on `http://127.0.0.1:5000` by default. Override the
bind address with the `HOST` and `PORT` environment variables:

```bash
HOST=0.0.0.0 PORT=8080 python run.py
```

By default the data is stored in `books.db` in the project root. Point the
service at a different database file with the `BOOK_API_DB` environment
variable:

```bash
BOOK_API_DB=/path/to/my_books.db python run.py
```

## API reference

All request and response bodies are JSON.

### `GET /health`

Liveness probe.

```json
{ "status": "ok" }
```

### `GET /books`

List all books. Supports an optional `?author=` query parameter to filter by
author (exact, case-sensitive match).

```
GET /books
GET /books?author=Frank+Herbert
```

Returns `200` with an array of book objects.

### `GET /books/{id}`

Retrieve a single book by its numeric id.

Returns `200` with the book, or `404` if it does not exist.

### `POST /books`

Create a new book. `title` and `author` are required; `year` and `isbn` are
optional.

```json
{
  "title": "Dune",
  "author": "Frank Herbert",
  "year": 1965,
  "isbn": "978-0441172719"
}
```

Returns `201` with the created book, or `400` if the payload is invalid.

### `PUT /books/{id}`

Update a book. Accepts any subset of `title`, `author`, `year`, `isbn`;
omitted fields are left unchanged.

Returns `200` with the updated book, `400` for an invalid payload, or `404`
if the book does not exist.

### `DELETE /books/{id}`

Delete a book.

Returns `200` with the removed book, or `404` if it does not exist.

### Book object

```json
{
  "id": 1,
  "title": "Dune",
  "author": "Frank Herbert",
  "year": 1965,
  "isbn": "978-0441172719"
}
```

## Testing

Run the test suite with pytest:

```bash
pytest
```

Or with a coverage report:

```bash
pytest --cov=book_api --cov-report=term-missing
```

The tests live in `tests/` and use an isolated temporary database per test,
so they never touch your real `books.db`.

## Project structure

```
.
├── book_api/
│   ├── __init__.py      # exports create_app
│   ├── app.py           # application factory + error handlers
│   ├── db.py            # SQLite schema and access helpers
│   └── routes.py        # request handlers and validation
├── tests/
│   ├── conftest.py      # app/client fixtures
│   └── test_book_api.py # integration tests
├── run.py               # server entry point
├── requirements.txt
├── requirements-dev.txt
├── pytest.ini
└── README.md
```
