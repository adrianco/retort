# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/server.ts | Process entry point: builds the repo + app and listens, with graceful shutdown | top-level (reads `PORT`, `DB_PATH`) |
| src/app.ts | Express app factory and all route handlers; JSON error handler | `createApp(repo)` |
| src/db.ts | SQLite-backed book repository using Node's built-in `node:sqlite` | `BookRepository`, `DuplicateIsbnError` |
| src/validation.ts | Request-body validation, ISBN normalisation, id parsing | `validateBookInput`, `normalizeIsbn`, `parseId` |
| src/types.ts | Shared TypeScript interfaces | `Book`, `BookInput` |
| tests/api.test.ts | Supertest integration tests over every endpoint | 24 `it` tests |
| tests/validation.test.ts | Unit tests for validation/ISBN/id helpers | 8 `it` tests |
