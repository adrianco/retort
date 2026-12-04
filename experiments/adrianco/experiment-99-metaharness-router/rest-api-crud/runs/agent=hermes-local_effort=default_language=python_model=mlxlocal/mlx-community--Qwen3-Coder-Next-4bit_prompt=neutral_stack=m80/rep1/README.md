# Book API REST Service

A REST API service for managing a book collection using Python and Flask.

## Features

- Create books (POST /books)
- List all books (GET /books)
- Filter books by author (GET /books?author={author})
- Get a single book (GET /books/{id})
- Update a book (PUT /books/{id})
- Delete a book (DELETE /books/{id})
- Health check (GET /health)

## Installation

1. Install dependencies:
```bash
pip install -r requirements.txt
```

2. Run the application:
```bash
python app.py
```

The API will be available at `http://localhost:5000`

## API Endpoints

### Health Check
```
GET /health
Response: {"status": "healthy"}
```

### List Books
```
GET /books
Response: [{"id": 1, "title": "...", "author": "...", ...}, ...]

With author filter:
GET /books?author=John%20Doe
```

### Create Book
```
POST /books
Content-Type: application/json

Body:
{
  "title": "Book Title",
  "author": "Author Name",
  "year": 2024,
  "isbn": "123-456-789"
}
Response: {"id": 1, "title": "...", "author": "...", "year": 2024, "isbn": "..."}
Status: 201 Created
```

### Get Book
```
GET /books/1
Response: {"id": 1, "title": "...", "author": "...", ...}
Status: 404 if not found
```

### Update Book
```
PUT /books/1
Content-Type: application/json

Body:
{
  "title": "Updated Title",
  "author": "Updated Author",
  "year": 2025
}
Response: {"id": 1, "title": "...", "author": "...", ...}
Status: 404 if not found
```

### Delete Book
```
DELETE /books/1
Response: {"message": "Book deleted successfully"}
Status: 404 if not found
```

## Testing

Run the tests:
```bash
python -m pytest test_app.py -v
```
