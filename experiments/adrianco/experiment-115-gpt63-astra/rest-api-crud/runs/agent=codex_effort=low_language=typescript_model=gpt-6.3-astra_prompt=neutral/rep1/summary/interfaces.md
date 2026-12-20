# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {status:'ok'}` | `api.ts:47` |
| GET | /books | `200 [Book]` (optional `?author=` exact filter) | `api.ts:50-54` |
| POST | /books | `201 Book` + `Location` header | `api.ts:56-60` |
| GET | /books/{id} | `200 Book` \| `404` | `api.ts:66-69` |
| PUT | /books/{id} | `200 Book` (full replace) \| `404` | `api.ts:70-73` |
| DELETE | /books/{id} | `200 {id}` \| `404` | `api.ts:75-77` |

Unsupported methods on a known path return `405` with an `Allow` header. Invalid
JSON / missing fields return `400`; unexpected errors return `500`.

## Library API

- `createApi(path: string): http.Server` — builds the SQLite-backed server; closes the DB on server `close`.

## Data schema

`books` table: `id` (INTEGER PK AUTOINCREMENT), `title` (TEXT NOT NULL),
`author` (TEXT NOT NULL), `year` (INTEGER, nullable), `isbn` (TEXT, nullable).
