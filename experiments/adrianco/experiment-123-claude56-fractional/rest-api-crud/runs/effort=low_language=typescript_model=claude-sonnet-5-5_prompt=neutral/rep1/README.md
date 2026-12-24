# Books API

TypeScript + Express REST API storing books in SQLite (Node's built-in `node:sqlite`, Node 22.5+).

## Setup / run
    npm install
    npm run build
    npm start        # PORT (default 3000), DB_PATH (default books.db)

## Test
    npm test

## Endpoints
- `GET /health`
- `POST /books` `{title, author, year?, isbn?}` → 201 (title/author required, else 400)
- `GET /books[?author=name]`
- `GET /books/{id}` → 404 if missing
- `PUT /books/{id}` → full update
- `DELETE /books/{id}` → 204
