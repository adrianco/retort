# Book collection API

Requires a C11 compiler, make, pkg-config, libmicrohttpd, json-c (0.15+),
SQLite (3.35+ for RETURNING), and Python 3 for tests.

On macOS with Homebrew, install the command line developer tools and run

    brew install pkg-config libmicrohttpd json-c sqlite python
    export PKG_CONFIG_PATH="$(brew --prefix sqlite)/lib/pkgconfig:$PKG_CONFIG_PATH"

On recent Debian or Ubuntu releases use

    sudo apt install build-essential pkg-config libmicrohttpd-dev libjson-c-dev libsqlite3-dev python3

Build, test, and start the service with

    make
    make test
    ./books

The service listens on all IPv4 interfaces using PORT (default 8080).
It creates DB_PATH (default books.db) on startup. Use a trusted network
because requests require no authentication. Stop with Ctrl-C.

    curl localhost:8080/health
    curl -H 'Content-Type: application/json' -d '{"title":"Kindred","author":"Octavia Butler","year":1979,"isbn":"0807083690"}' localhost:8080/books
    curl localhost:8080/books
    curl 'localhost:8080/books?author=Octavia%20Butler'
    curl localhost:8080/books/1
    curl -X PUT -H 'Content-Type: application/json' -d '{"title":"Kindred","author":"Octavia E. Butler","year":1979}' localhost:8080/books/1
    curl -X DELETE localhost:8080/books/1

Use the ID returned by POST (201) in subsequent requests. PUT replaces
the whole book. Both writes require nonblank title and author strings.
Missing year (integer) and isbn (string) become null. List results are
ordered by ID with optional exact, case-sensitive author matching.
GET, PUT and DELETE return 200 with JSON. DELETE returns the removed book.
Invalid input returns 400, missing books return 404 and bodies over 64 KiB
return 413.

Tests send HTTP through a Unix socket pair to a test build of the same
service and use temporary SQLite databases. No TCP port is needed.
