# Interfaces

## HTTP routes

| Method | Path | Returns | Handler |
|--------|------|---------|---------|
| GET | /health | `200 {"status":"ok"}` | `router.ex:14` |
| POST | /books | `201 Book` / `400 {error}` | `router.ex:30` |
| GET | /books | `200 [Book]` (optional `?author=` substring filter) | `router.ex:18` |
| GET | /books/:id | `200 Book` / `404 {error}` | `router.ex:41` |
| PUT | /books/:id | `200 Book` / `400 {error}` / `404 {error}` | `router.ex:54` |
| DELETE | /books/:id | `204` / `404 {error}` | `router.ex:68` |
| (any) | /* | `404 {"error":"not found"}` | `router.ex:81` |

All responses are `application/json` (except the empty 204 on DELETE).

## Data schema

`books` table (SQLite, `repo.ex:59`):

- `id` INTEGER PRIMARY KEY AUTOINCREMENT
- `title` TEXT NOT NULL
- `author` TEXT NOT NULL
- `year` INTEGER (nullable)
- `isbn` TEXT (nullable)

## Validation

- `title` and `author` required, non-blank, string-typed (`books.ex:73`).
- `year` must be an integer (whole floats coerced); `isbn` must be a string (ints coerced) (`books.ex:82`, `books.ex:95`).
- PUT merges: omitted fields keep stored values; explicit `null` clears `year`/`isbn` but rejects null `title`/`author` (`books.ex:102`).
- `?author=` filter uses case-insensitive `LIKE` with `%`/`_`/`\` escaped (`repo.ex:205`).
