# Book Collection API

Flask + SQLite REST API.

## Setup
```
python3 -m venv .venv && .venv/bin/pip install -r requirements.txt
```

## Run
```
.venv/bin/python app.py   # http://localhost:5000 (PORT, BOOKS_DB env vars optional)
```

## Endpoints
- `GET /health`
- `POST /books` — JSON `{title, author, year?, isbn?}`; title & author required → 201
- `GET /books[?author=Name]`
- `GET /books/{id}` → 200 / 404
- `PUT /books/{id}` — partial update → 200 / 400 / 404
- `DELETE /books/{id}` → 204 / 404

## Test
```
.venv/bin/pytest -q
```
