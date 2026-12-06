# Book API REST Service

A REST API service for managing a book collection, built with Flask and SQLite.

## Features

- Complete CRUD operations for books (Create, Read, Update, Delete)
- Filtering support for books by author
- Input validation with proper error handling
- RESTful API design with correct HTTP methods and status codes
- SQLite database for persistent storage
- Health check endpoint

## API Endpoints

### Health Check
- `GET /health` - Returns the health status of the service

### Books
- `GET /books` - List all books (supports optional `?author=` filter)
- `POST /books` - Create a new book
- `GET /books/{id}` - Get a single book by ID
- `PUT /books/{id}` - Update an existing book
- `DELETE /books/{id}` - Delete a book

## Book Object Structure

```json
{
  "id": 1,
  "title": "The Great Gatsby",
  "author": "F. Scott Fitzgerald",
  "year": 1925,
  "isbn": "978-0743273565",
  "created_at": "2024-01-01 12:00:00",
  "updated_at": "2024-01-01 12:00:00"
}
```

## Setup and Running

### Prerequisites

- Python 3.7 or higher
- pip (Python package manager)

### Installation

1. Create a virtual environment (recommended):
   ```bash
   python3 -m venv venv
   source venv/bin/metactivate  # On Windows: venv\Scripts\activate
   ```

2. Install dependencies:
   ```bash
   pip install -r requirements.txt
   ```

3. Run the application:
   ```bash
   python app.py
   ```

The API will be available at `http://localhost:5000`

## API Usage Examples

### Create a new book

```bash
curl -X POST http://localhost:5000/books \
  -H "Content-Type: application/json" \
  -d '{
    "title": "The Great Gatsby",
    "author": "F. Scott Fitzgerald",
    "year": 1925,
    "isbn": "978-0743273565"
  }'
```

### Get all books

```bash
curl http://localhost:5000/books
```

### Get books by author

```bash
curl "http://localhost:5000/books?author=F. Scott Fitzgerald"
```

### Get a specific book

```bash
curl http://localhost:5000/books/1
```

### Update a book

```bash
curl -X PUT http://localhost:5000/books/1 \
  -H "Content-Type: application/json" \
  -d '{
    "title": "The Great Gatsby (Updated)",
    "year": 1926
  }'
```

### Delete a book

```bash
curl -X DELETE http://localhost:5000/books/1
```

### Health check

```bash
curl http://localhost:5000/health
```

## HTTP Status Codes

- `200 OK` - Successful GET, PUT requests
- `201 Created` - Successful POST request (book created)
- `204 No Content` - Successful DELETE request
- `400 Bad Request` - Invalid input (missing required fields)
- `404 Not Found` - Book not found
- `500 Internal Server Error` - Server error

## Database Schema

The SQLite database contains a single table `books` with the following structure:

```sql
CREATE TABLE books (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL,
    author TEXT NOT NULL,
    year INTEGER,
    isbn TEXT,
    created_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP,
    updated_at TIMESTAMP DEFAULT CURRENT_TIMESTAMP
);
```

## Testing

Run the test suite:

```bash
pytest test_app.py
```

The tests cover:
- Health check endpoint
- Creating books (POST /books)
- Listing books with and without author filter
- Getting a single book by ID
- Updating books (PUT /books/{id})
- Deleting books (DELETE /books/{id})
- Input validation
- Error handling (404 for non-existent books)

## Technical Details

- **Framework**: Flask 3.1.3
- **Database**: SQLite (embedded, file-based)
- **Python Version**: 3.7+
- **Dependencies**: Flask only (minimal dependencies)

## Project Structure

```
.
├── app.py              # Main Flask application
├── requirements.txt    # Python dependencies
├── README.md          # This file
├── test_app.py        # Test suite
└── books.db           # SQLite database (created on first run)
```

## Notes

- The database file `books.db` is created automatically on first run
- All timestamps are stored in UTC
- The API expects and returns JSON
- All responses include appropriate HTTP status codes
- Input validation ensures that title and author are required fields