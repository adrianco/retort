# Book Collection REST API

A small REST API service for managing a book collection, built with **Flask** and
**SQLite**. All data is stored in a local SQLite database file (`books.db`), and
every response is JSON with appropriate HTTP status codes.

## Features

- CRUD endpoints for books (`POST`, `GET`, `PUT`, `DELETE`)
- Author filtering on the list endpoint (`GET /books?author=...`)
- Input validation (`title` and `author` are required; `year` must be an integer)
- Health check endpoint (`GET /health`)
- Consistent JSON error responses, including for routing errors

## Project structure

```
.
├── app.py              # Flask application (routes + SQLite data layer)
├── tests/
│   └── test_api.py     # Integration tests (Flask test client)
├── requirements.txt    # Python dependencies
├── pytest.ini          # Test configuration
└── README.md
```

## Setup

Requires Python 3.10+.

```bash
# 1. Create and activate a virtual environment
python3 -m venv venv
source venv/bin/activate        # on Windows: venv\Scripts\activate

# 2. Install dependencies
pip install -r requirements.txt
```

## Run

```bash
python app.py
```

The server starts on `http://127.0.0.1:5000` by default. Override with:

```bash
HOST=0.0.0.0 PORT=8080 python app.py
```

The SQLite database file (`books.db`) is created automatically on first use in
the current working directory. Point it elsewhere with:

```bash
BOOKS_DB=/path/to/your.db python app.py
```

Alternatively, run with any WSGI server, e.g. `flask --app app run` or
`gunicorn app:app`.

## API reference

All request and response bodies are JSON.

| Method | Path          | Description                              | Success |
| ------ | ------------- | ---------------------------------------- | ------- |
| GET    | `/health`    | Health check                          | 200     |
| GET    | `/books`    | List all books (optional `?author=` filter) | 200     |
| POST   | `/books`    | Create a new book                     | 201     |
| GET    | `/books/{id}` | Get a single book                    | 200     |
| PUT    | `/books/{id}` | Update a book (partial updates allowed) | 200     |
| DELETE | `/books/{id}` | Delete a book                       | 204     |

Error responses use the form `{"error": "<message>"}` with status `400`
(validation), `404` (not found), or `405` (wrong method).

### Book object

```json
{
  "id": 1,
  "title": "Dune",
  "author": "Frank Herbert",
  "year": 1965,
  "isbn": "978-0441013593"
}
```

`title` and `author` are required. `year` (integer) and `isbn` (string) are
optional and default to `null`.

### Examples

```bash
# Health check
curl http://127.0.0.1:5000/health

# Create a book
curl -X POST http://127.0.0.1:5000/books \
  -H 'Content-Type: application/json' \
  -d '{"title": "Dune", "author": "Frank Herbert", "year": 1965, "isbn": "978-0441013593"}'

# List all books
curl http://127.0.0.1:5000/books

# Filter by author (case-insensitive)
curl "http://127.0.0.1:5000/books?author=Frank Herbert"

# Get one book
curl http://127.0.0.1:5000/books/1

# Update a book (only the provided fields change)
curl -X PUT http://127.0.0.1:5000/books/1 \
  -H 'Content-Type: application/json' \
  -d '{"year": 1966}'

# Delete a book
curl -X DELETE http://127.0.0.1:5000/books/1
```

## Tests

The test suite uses Flask's built-in test client against an isolated temporary
database, so no server or network access is needed.

```bash
# Run all tests
pytest

# Run with coverage
pytest --cov=app --cov-report=term-missing
```

The suite covers health checks, CRUD operations, the author filter, validation
rules, and error/status-code behaviour (26 tests).