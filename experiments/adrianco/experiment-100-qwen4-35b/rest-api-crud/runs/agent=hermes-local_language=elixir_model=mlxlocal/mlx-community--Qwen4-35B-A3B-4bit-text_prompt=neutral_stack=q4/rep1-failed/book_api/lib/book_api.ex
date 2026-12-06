defmodule BookApi do
  @moduledoc """
  Book API — a REST service for managing a book collection.

  This module is a thin facade over `BookApi.Books`, exposing the same CRUD
  functions for convenience (e.g. in an IEx session or from tests).
  """

  delegate list: [], to: BookApi.Books
  delegate list_by_author: [], to: BookApi.Books
  delegate get: [], to: BookApi.Books
  delegate create: [], to: BookApi.Books
  delegate update: [], to: BookApi.Books
  delegate delete: [], to: BookApi.Books
end