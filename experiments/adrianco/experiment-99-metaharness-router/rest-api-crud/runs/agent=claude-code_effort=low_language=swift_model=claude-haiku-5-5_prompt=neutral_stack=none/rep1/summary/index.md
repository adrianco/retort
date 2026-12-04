# Architecture summary: BookAPI (Swift / Hummingbird 2)

A small, cleanly layered REST service. 4 source files + 1 test file, 522 LOC total.

## Modules

- **`Sources/BookAPI/Book.swift`** — domain + validation. `Book` (persisted/returned),
  `BookInput` (raw decode, all-optional so every validation problem is reported at once),
  `BookFields` (validated, ready to persist), `ValidationFailure`, and `BookValidator`
  (title/author required, year range `0...9999`, ISBN-10/13 shape check).
- **`Sources/BookAPI/BookStore.swift`** — persistence. A Swift `actor` wrapping a raw
  `SQLite3` handle; all DB access serialized by the actor. CRUD + `list(author:)`
  (case-insensitive) + `ping()` for health. Schema created on init; `:memory:` path used
  by tests.
- **`Sources/BookAPI/Routes.swift`** — HTTP layer. `buildRouter(store:)` wires the six
  endpoints + `/health`, JSON encode/decode helpers, structured error bodies, and a 64 KiB
  body cap.
- **`Sources/BookAPIServer/main.swift`** — composition root. Reads `BOOKS_DB_PATH`/`PORT`
  from the environment, builds the store and router, runs the Hummingbird app.

## Request flow

`main` → `buildRouter(store:)` → per-route closure → `BookValidator.validate` →
`BookStore` (actor) → `jsonResponse`/`errorResponse`. Status codes: 201 create, 200
get/list/update, 204 delete, 400 validation/bad id/bad JSON, 404 missing, 503 unhealthy.

## Tests

`Tests/BookAPITests/BookAPITests.swift` — 7 `async` XCTest cases using
`HummingbirdTesting`'s in-process `.router` client against a fresh `:memory:` DB per test.
Covers health, create+fetch, validation rejection, author filter, update+delete+404,
bad-id 400, and validator unit rules. No skipped/disabled tests.
