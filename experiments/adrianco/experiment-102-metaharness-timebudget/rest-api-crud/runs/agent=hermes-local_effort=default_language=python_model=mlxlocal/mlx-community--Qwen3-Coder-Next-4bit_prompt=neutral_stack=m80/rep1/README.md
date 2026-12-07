# Book Collection REST API

A REST API service for managing a book collection built with Python, Flask, and SQLite.

## Features

- **Health Check**: `GET /health` - Returns API health status
- **Create Book**: `POST /books` - Create a new book
- **List Books**: `GET /books` - List all books (supports `?author=` filter)
- **Get Book**: `GET /books/{id}` - Get a single book by ID
- **Update Book**: `PUT /books/{id}` - Update a book
- **Delete Book**: `DELETE /books/{id}` - Delete a book

## Requirements

- Python 3.8 or higher
- pip (Python package manager)

## Installation

1. Clone or copy the project files to your directory

2. Install dependencies:
```bash
pip install -r requirements.txt
```

## Usage

### Running the Server

```bash
python app.py
```

The server will start on `http://localhost:5000`

### API Endpoints

#### Health Check
```bash
curl http://localhost:5000/health
```

Response:
```json
{
  "status": "healthy",
  "timestamp": "2026-12-07T..."
}
```

#### Create a Book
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

#### List All Books
```bash
curl http://localhost:5000/books
```

#### Filter Books by Author
```bash
curl "http://localhost:5000/books?author=fitzgerald"
```

#### Get a Single Book
```bash
curl http://localhost:5000/books/1
```

#### Update a Book
```bash
curl -X PUT http://localhost:5000/books/1 \
  -H "Content-Type: application/json" \
  -d '{
    "title": "Updated Title",
    "year": 1926
  }'
```

#### Delete a Book
```bash
curl -X DELETE http://localhost:5000/books/1
```

## Input Validation

The API validates:
- **Title**: Required, cannot be empty
- **Author**: Required, cannot be empty
- **Year**: Optional, must be a valid year (0-9999) if provided
- **ISBN**: Optional, must be 10 or 13 characters (digits only, or ISBN-10 with 'X' check digit)

## Running Tests

```bash
pytest
```

Or with verbose output:
```bash
pytest -v
```

## Database

The API uses SQLite with a file named `books.db` in the current directory. The database is automatically created on first run.

## Project Structure

- `app.py` - Main application code with Flask routes and SQLAlchemy models
- `test_app.py` - Integration tests for the API
- `requirements.txt` - Python dependencies
- `README.md` - This file

## Error Responses

The API returns appropriate HTTP status codes:
- `200 OK` - Success
- `201 Created` - Resource created
- `400 Bad Request` - Validation error or missing body
- `404 Not Found` - Resource not found
- `500 Internal Server Error` - Database or server error

Error responses include a JSON body with error details:
```json
{
  "error": "Validation failed",
  "details": ["Title is required"]
}
```
