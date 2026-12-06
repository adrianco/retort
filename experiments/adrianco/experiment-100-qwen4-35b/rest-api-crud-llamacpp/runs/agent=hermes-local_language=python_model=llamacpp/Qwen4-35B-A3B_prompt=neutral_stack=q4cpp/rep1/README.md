# Book Collection REST API

A REST API service for managing a book collection, built with **Python**,
**Flask**, and **SQLite**.

## Features

- Full CRUD for books (title, author, year, ISBN)
- List books with optional `?author=` filter (case-insensitive exact match)
- Input validation: `title` and `author` are required; `year` must be an integer
- JSON responses with appropriate HTTP status codes
- Health check endpoint
- Embedded SQLite storage — no external database server needed

## Project layout

```
app.py           # Flask application and all API endpoints
test_app.py      # Integration tests (pytest)
requirements.txt # Runtime dependencies
books.db         # SQLite database (created automatically on first run)
```

## Setup

Requires Python 3.10+.

```bash
# 1. Create and activate a virtual environment (optional but recommended)
python3 -m venv venv
source venv/bin/activate        # macOS/Linux
# venv\Scripts\activate         # Windows

# 2. Install dependencies
pip install -r requirements.txt
```

## Run

```bash
python app.py
```

The API listens on `http://127.0.0.1:5000` by default.
Override the port with the `PORT` environment variable:

```bash
PORT=8080 python app.py
```

The SQLite database file (`books.db`) is created next to `app.py` on first
start. To use a different location, set `BOOK_API_DB`:

```bash
BOOK_API_DB=/path/to/my_books.db python app.py
```

## API

All responses are JSON. Errors are returned as `{"error": "<message>"}`.

| Method | Path           | Description                          | Success | Errors        |
|--------|----------------|--------------------------------------|---------|---------------|
| GET    | `/health`      | Health check                         | 200     | —             |
| POST   | `/books`       | Create a book                        | 201     | 400           |
| GET    | `/books`       | List books (`?author=` filter)       | 200     | —             |
| GET    | `/books/<id>`  | Get one book                         | 200     | 404           |
| PUT    | `/books/<id>`  | Update a book                        | 200     | 400, 404      |
| DELETE | `/books/<id>`  | Delete a book                        | 204     | 404           |

### Book object

```json
{
  "id": 1,
  "title": "The Hobbit",
  "author": "J. R. R. Tolkien",
  "year": 1937,
  "isbn": "978-0547928227"
}
```

`year` and `isbn` are optional on create/update and stored as `null` when
omitted. `title` and `author` are required and must be non-empty strings.

### Examples

```bash
# Health check
curl http://127.0.0.1:5000/health

# Create a book
curl -X POST http://127.0.0.1:5000/books \
  -H "Content-Type: application/json" \
  -d '{"title": "The Hobbit", "author": "J. R. R. Tolkien", "year": 1937, "isbn": "978-0547928227"}'

# List all books
curl http://127.0.0.1:5000/books

# List books by author
curl "http://127.0.0.1:5000/books?author=J.%20R.%20R.%20Tolkien"

# Get one book
curl http://127.0.0.1:5000/books/1

# Update a book
curl -X PUT http://127.0.0.1:5000/books/1 \
  -H "Content-Type: application/json" \
  -d '{"title": "The Hobbit", "author": "J. R. R. Tolkien", "year": 1966, "isbn": "978-0261103283"}'

# Delete a book
curl -X DELETE http://127.0.0.1:5000/books/1
```

## Tests

Integration tests run against a fresh temporary SQLite database per test,
so they never touch your real `books.db`.

```bash
pip install pytest pytest-cov   # or: pip install -r requirements-dev.txt
python -m pytest test_app.py -v
```

With coverage:

```bash
python -m pytest --cov=app test_app.py
```