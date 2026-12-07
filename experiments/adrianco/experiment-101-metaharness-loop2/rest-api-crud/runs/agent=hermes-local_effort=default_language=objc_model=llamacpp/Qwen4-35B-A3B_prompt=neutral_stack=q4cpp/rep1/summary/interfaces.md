# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {status:"ok"}` | `BookAPI.m:handleHealth` |
| POST | /books | `201 {book}` \| `400` | `BookAPI.m:handleCreate` |
| GET | /books | `200 {books,count}` (optional `?author=`) | `BookAPI.m:handleList` |
| GET | /books/{id} | `200 {book}` \| `404` \| `400` (bad id) | `BookAPI.m:handleGet` |
| PUT | /books/{id} | `200 {book}` \| `400` \| `404` | `BookAPI.m:handleUpdate` |
| DELETE | /books/{id} | `200 {deleted,id}` \| `404` | `BookAPI.m:handleDelete` |

Unmatched paths return `404`; unsupported methods on a matched path return `405`.

## CLI

`bookapi [--port <n>] [--db <path>] [-h|--help]` — `--port` default 8080 (0 = any free port), `--db` default `books.db`.

## Data schema

`books` table (SQLite): `id INTEGER PK AUTOINCREMENT`, `title TEXT NOT NULL`, `author TEXT NOT NULL`, `year INTEGER`, `isbn TEXT`.
