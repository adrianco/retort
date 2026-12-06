book_api
=====

An Erlang/OTP REST API for managing a book collection.

Features
--------

- POST /books - Create a new book (title, author, year, isbn)
- GET /books - List all books (supports ?author= filter)
- GET /books/{id} - Get a single book by ID
- PUT /books/{id} - Update a book
- DELETE /books/{id} - Delete a book
- GET /health - Health check endpoint

Technical Stack
---------------

- Erlang/OTP
- rebar3 (OTP release structure)
- Cowboy 2.12.0 (HTTP server)
- JSX (JSON encoding)
- JSON file storage (books.db)

Setup and Run
-------------

    # Compile
    $ rebar3 compile

    # Run tests
    $ rebar3 eunit

    # Build release
    $ rebar3 release

    # Start the server
    $ _build/default/rel/book_api/bin/book_api start

The server listens on port 8080 by default.

API Examples
------------

    # Create a book
    curl -X POST "http://localhost:8080/books?title=The+Great+Gatsby&author=F.+Scott+Fitzgerald&year=1925&isbn=978-0743273565"

    # List all books
    curl http://localhost:8080/books

    # Filter by author
    curl "http://localhost:8080/books?author=Orwell"

    # Get a single book
    curl http://localhost:8080/books/1

    # Update a book
    curl -X PUT "http://localhost:8080/books/1?title=The+Great+Gatsby+(Revised)"

    # Delete a book
    curl -X DELETE http://localhost:8080/books/1

    # Health check
    curl http://localhost:8080/health
