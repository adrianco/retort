# Book collection API

Install a C++17 compiler, CMake 3.20+, Boost 1.75+ with Beast and JSON, and SQLite 3 development files. On macOS with Xcode command line tools, run `brew install cmake boost sqlite`.

```sh
cmake -S . -B build
cmake --build build
ctest --test-dir build --output-on-failure
./build/books 8080 books.db
```

Both arguments are optional and default to the values shown. The server listens on all IPv4 interfaces and creates the database automatically. Use a trusted network because there is no authentication.

From another terminal run

```sh
curl -H 'Content-Type: application/json' -d '{"title":"Home","author":"A Smith","year":2020,"isbn":"001"}' http://localhost:8080/books
curl 'http://localhost:8080/books?author=A+Smith'
```

POST /books creates a book (201). PUT /books/{id} replaces it (200). Both require nonblank title and author strings. Optional year (integer) and isbn (string) default to null. Invalid input returns 400.

GET /books returns an array ordered by ID with an optional exact author filter. GET /books/{id} returns one book. DELETE /books/{id} returns the deleted ID. Missing books return 404. GET /health returns JSON with status ok.

CTest exercises the handlers with in-memory SQLite. Run `python3 tests.py ./build/books` for additional HTTP and restart tests using temporary ports and databases.
