# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| `src/main.cpp` | CLI/env config, server bootstrap | `main()` |
| `src/book_server.cpp` | HTTP routing, error handler, id parsing | `make_server(BookStore&)` |
| `src/book_store.cpp` | SQLite-backed, mutex-guarded storage | `BookStore::{list,get,create,update,remove,healthy}` |
| `src/json_book.cpp` | JSON parse/validate/serialize (cJSON) | `parse_book_json`, `book_to_json`, `books_to_json`, `error_json` |
| `src/book.h` | `Book` record (id, title, author, optional year/isbn) | `struct Book` |
| `tests/test_book_api.cpp` | unit + real-socket integration tests | 12 test functions, `main()` |
| `third_party/httplib`, `third_party/cJSON` | vendored MIT deps | header/single-file |
| `CMakeLists.txt` | build (C++17, `-Wall -Wextra`), `bookserver` + `bookapi_tests` | — |
