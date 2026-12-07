# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/books/core.clj | Entry point; starts Jetty, reads DB_PATH/PORT env | `start`, `-main` |
| src/books/handler.clj | Ring handler + Compojure route table, JSON encoding | `app`, `make-routes` |
| src/books/db.clj | SQLite persistence via next.jdbc; schema + CRUD | `datasource`, `insert!`, `find-by-id`, `find-all`, `update!`, `delete!`, `ping` |
| src/books/validation.clj | Validates/normalises book payloads | `validate-book` |
| test/books/api_test.clj | API integration tests (ring-mock) | 5 `deftest` functions |
