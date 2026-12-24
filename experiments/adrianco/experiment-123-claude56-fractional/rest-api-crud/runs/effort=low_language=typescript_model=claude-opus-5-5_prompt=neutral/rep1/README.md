# Books API

REST API for a book collection, written in TypeScript using Node's built-in `http` and `node:sqlite` (requires Node 22.5+; tested on Node 26).

## Setup & run
```
npm install
npm run build
npm start          # PORT=3000, DB_PATH=books.db by default
```

## Endpoints
- `GET /health`
- `POST /books` — `{title, author, year?, isbn?}` (title & author required) → 201
- `GET /books[?author=Name]` (case-insensitive exact match)
- `GET /books/:id` → 200 / 404
- `PUT /books/:id` — full replacement, same validation → 200 / 400 / 404
- `DELETE /books/:id` → 204 / 404

## Tests
```
npm test
```
