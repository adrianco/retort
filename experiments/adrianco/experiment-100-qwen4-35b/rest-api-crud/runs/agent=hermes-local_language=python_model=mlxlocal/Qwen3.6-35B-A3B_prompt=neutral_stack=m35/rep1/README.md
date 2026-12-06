# Book Collection REST API

A Python REST API for managing a book collection, built with Flask and SQLite.

## Endpoints

| Method   | Path              | Description                    |
|----------|-------------------|--------------------------------|
| GET      | /health           | Health check                   |
| POST     | /books            | Create a new book              |
| GET      | /books            | List all books (optional `?author=` filter) |
| GET      | /books/{id}       | Get a single book by ID        |
| PUT      | /books/{id}       | Update a book                  |
| DELETE   | /books/{id}       | Delete a book                  |

## Setup

1. Create and activate a virtual environment:

```bash
python3 -m venv venv
source venv/bin/activate
```

2. Install dependencies:

```bash
pip install flask
```

3. Run the application:

```bash
python app.py
```

The server starts on `http://localhost:5000`.

## Running Tests

```bash
pytest test_app.py -v
```

15 integration tests covering all endpoints, validation, and error cases.

## Data Model

| Field   | Type   | Required |
|---------|--------|----------|
| id      | int    | auto     |
| title   | string | yes      |
| author  | string | yes      |
| year    | int    | no       |
| isbn    | string | no       |
