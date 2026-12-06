defmodule BookApi do
  @moduledoc """
  BookApi is a REST API service for managing a book collection.

  ## Endpoints

  - `POST /books` — Create a new book
  - `GET /books` — List all books (supports `?author=` filter)
  - `GET /books/:id` — Get a single book by ID
  - `PUT /books/:id` — Update a book
  - `DELETE /books/:id` — Delete a book
  - `GET /health` — Health check endpoint
  """
end
