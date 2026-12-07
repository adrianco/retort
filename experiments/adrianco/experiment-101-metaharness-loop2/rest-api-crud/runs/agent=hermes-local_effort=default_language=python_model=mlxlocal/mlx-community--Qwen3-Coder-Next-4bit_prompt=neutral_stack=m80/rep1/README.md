# Book API REST Service

A REST API service for managing a book collection built with Python Flask and SQLite.

## Features

- Create, read, update, and delete books (CRUD operations)
- Filter books by author
- Health check endpoint
- Input validation
- SQLite database for persistent storage

## Installation

1. Ensure you have Python 3.8+ installed
2. Install dependencies:
```bash
pip install -r requirements.txt
```

## Running the Application

```bash
python app.py
```

The API will be available at `http://localhost:5000`

## API Endpoints

### Health Check
```
GET /health
```
Returns: `{"status": "healthy"}`

### Create Book
```
POST /books
Content-Type: application/json

Body:
{
    "title": "Book Title",
    "author": "Author Name",
    "year": 2024,
    "isbn": "123-456789"
}
```
Returns: Created book with ID (201 status)

### Get All Books
```
GET /books
```
Optionally filter by author:
```
GET /books?author=Author Name
```

### Get Book by ID
```
GET /books/{id}
```

### Update Book
```
PUT /books/{id}
Content-Type: application/json

Body (any fields to update):
{
    "title": "New Title",
    "author": "New Author"
}
```

### Delete Book
```
DELETE /books/{id}
```

## Testing

Run the test suite:
```bash
python -m unittest test_app.py
```

Or run tests with verbose output:
```bash
python -m unittest test_app.py -v
```

## Project Structure

- `app.py` - Main application with all API endpoints
- `test_app.py` - Unit and integration tests
- `requirements.txt` - Python dependencies
- `books.db` - SQLite database (created on first run)

## License

MIT
