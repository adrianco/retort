# Book API REST Service

A REST API service for managing a book collection using Python, Flask, and SQLite.

## Features

- Create, read, update, and delete books
- Filter books by author
- Health check endpoint
- Input validation
- SQLite database storage

## Setup

1. Install dependencies:

```bash
pip install -r requirements.txt
```

2. Run the server:

```bash
python app.py
```

The server will start on `http://localhost:5000`.

## API Endpoints

### Health Check
- `GET /health` - Returns health status

### Books
- `GET /books` - List all books (supports `?author=` filter)
- `GET /books/{id}` - Get a single book by ID
- `POST /books` - Create a new book (requires `title` and `author`)
- `PUT /books/{id}` - Update a book (requires `title` and `author`)
- `DELETE /books/{id}` - Delete a book

## Example Usage

### Create a book
```bash
curl -X POST http://localhost:5000/books \
  -H "Content-Type: application/json" \
  -d '{"title": "The Great Gatsby", "author": "F. Scott Fitzgerald", "year": 1925}'
```

### Get all books
```bash
curl http://localhost:5000/books
```

### Filter by author
```bash
curl http://localhost:5000/books?author=F.%20Scott%20Fitzgerald
```

### Update a book
```bash
curl -X PUT http://localhost:5000/books/1 \
  -H "Content-Type: application/json" \
  -d '{"title": "Updated Title"}'
```

### Delete a book
```bash
curl -X DELETE http://localhost:5000/books/1
```

## Testing

Run the tests with pytest:

```bash
pytest test_app.py -v
```

## Requirements

- Python 3.7+
- Flask
- SQLite (built-in)
