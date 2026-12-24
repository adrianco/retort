# Books API (Rust, axum + SQLite)

## Run
    cargo run            # listens on 0.0.0.0:3000, DB file books.db
Env vars: `BIND_ADDR`, `DATABASE_PATH`.

## Test
    cargo test

## Endpoints
- `POST /books` `{title, author, year?, isbn?}` → 201 (422 if title/author missing)
- `GET /books[?author=Name]` → 200
- `GET /books/{id}` → 200 / 404
- `PUT /books/{id}` → 200 / 404 / 422
- `DELETE /books/{id}` → 204 / 404
- `GET /health` → `{"status":"ok"}`
