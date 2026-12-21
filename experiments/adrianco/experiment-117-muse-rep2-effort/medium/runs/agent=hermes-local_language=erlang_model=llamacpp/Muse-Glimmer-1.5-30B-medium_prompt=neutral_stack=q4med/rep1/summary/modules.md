# Modules

| Path | Purpose | Entry points |
|------|---------|--------------|
| src/books_app.erl | OTP application: compiles Cowboy routes, starts listener on port 8080, starts supervisor | `start/2`, `stop/1` |
| src/books_sup.erl | one_for_one supervisor owning the store gen_server | `start_link/0`, `init/1` |
| src/books_handler.erl | Cowboy handler: routing, body read, JSON parse/validation, status codes | `init/2` |
| src/books_store.erl | gen_server over Mnesia: CRUD, author filter, ETS id counter | `create/1`, `get/1`, `list_all/0`, `list_by_author/1`, `update/2`, `delete/1` |
| src/books.app.src | Application resource file (deps, mod) | — |
| test/books_tests.erl | EUnit integration tests over real HTTP via httpc | 7 test functions |
