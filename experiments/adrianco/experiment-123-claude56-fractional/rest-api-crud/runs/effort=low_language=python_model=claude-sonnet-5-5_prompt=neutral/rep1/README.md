# Books API (Flask + SQLite)

## Setup
    python -m venv venv && . venv/bin/activate
    pip install -r requirements.txt

## Run
    python app.py   # http://localhost:5000 (env: PORT, BOOKS_DB)

## Endpoints
- POST /books, GET /books[?author=], GET/PUT/DELETE /books/{id}, GET /health
- title and author required; year integer; invalid input -> 400, missing -> 404.

## Test
    pytest
