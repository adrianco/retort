defmodule BooksAPI.Books do
  @moduledoc """
  Domain layer for the book collection: input validation and CRUD,
  backed by `BooksAPI.Repo`.

  All fallible functions return tagged tuples so the router can map them
  onto HTTP status codes:

    * `{:ok, book}` / `{:ok, books}` — success
    * `{:error, message}` — validation failure (HTTP 400)
    * `:not_found` / `{:error, :not_found}` — unknown id (HTTP 404)
  """

  alias BooksAPI.Repo

  @doc "All books, ordered by id."
  def list_books, do: Repo.list_books()

  @doc "Books whose author contains `filter`, case-insensitively."
  def list_books_by_author(filter) when is_binary(filter),
    do: Repo.search_books_by_author(filter)

  @doc "Fetch one book by id. Returns `{:ok, book}` or `:error`."
  def get_book(id) when is_integer(id), do: Repo.get_book(id)

  @doc """
  Create a book from a decoded request-body map.

  `title` and `author` are required non-empty strings; `year` must be an
  integer (whole floats are accepted and stored as integers); `isbn` must
  be a string (or nil).
  """
  def create_book(params) when is_map(params) do
    with {:ok, title} <- validate_required_string(params["title"], "title"),
         {:ok, author} <- validate_required_string(params["author"], "author"),
         {:ok, year} <- validate_year(params["year"]),
         {:ok, isbn} <- validate_isbn(params["isbn"]) do
      Repo.insert_book(%{title: title, author: author, year: year, isbn: isbn})
    end
  end

  def create_book(_params), do: {:error, "request body must be a JSON object"}

  @doc """
  Update a book from a decoded request-body map.

  Fields omitted from the body keep their stored values; explicit `null`
  clears optional fields (`year`, `isbn`). The merged result must still
  have a non-empty `title` and `author`.
  """
  def update_book(id, params) when is_integer(id) and is_map(params) do
    case Repo.get_book(id) do
      :error ->
        {:error, :not_found}

      {:ok, existing} ->
        with {:ok, title} <- merge_required_string(params, existing, :title, "title"),
             {:ok, author} <- merge_required_string(params, existing, :author, "author"),
             {:ok, year} <- merge_year(params, existing),
             {:ok, isbn} <- merge_isbn(params, existing) do
          Repo.update_book(id, %{title: title, author: author, year: year, isbn: isbn})
        end
    end
  end

  def update_book(_id, _params), do: {:error, "request body must be a JSON object"}

  @doc "Delete a book by id. Returns `:ok` or `:not_found`."
  def delete_book(id) when is_integer(id), do: Repo.delete_book(id)

  # --- Validation helpers ---

  defp validate_required_string(value, field) do
    cond do
      is_nil(value) -> {:error, "#{field} is required"}
      not is_binary(value) -> {:error, "#{field} must be a string"}
      String.trim(value) == "" -> {:error, "#{field} is required"}
      true -> {:ok, String.trim(value)}
    end
  end

  defp validate_year(nil), do: {:ok, nil}
  defp validate_year(value) when is_integer(value), do: {:ok, value}

  defp validate_year(value) when is_float(value) do
    if value == trunc(value) do
      {:ok, trunc(value)}
    else
      {:error, "year must be an integer"}
    end
  end

  defp validate_year(_value), do: {:error, "year must be an integer"}

  defp validate_isbn(nil), do: {:ok, nil}
  defp validate_isbn(value) when is_binary(value), do: {:ok, value}
  defp validate_isbn(value) when is_integer(value), do: {:ok, Integer.to_string(value)}
  defp validate_isbn(_value), do: {:error, "isbn must be a string"}

  # --- Merge helpers (PUT semantics) ---

  defp merge_required_string(params, existing, key, field) do
    case Map.fetch(params, field) do
      :error ->
        {:ok, Map.get(existing, key)}

      {:ok, nil} ->
        {:error, "#{field} is required"}

      {:ok, value} ->
        validate_required_string(value, field)
    end
  end

  defp merge_year(params, existing) do
    case Map.fetch(params, "year") do
      :error -> {:ok, existing.year}
      {:ok, value} -> validate_year(value)
    end
  end

  defp merge_isbn(params, existing) do
    case Map.fetch(params, "isbn") do
      :error -> {:ok, existing.isbn}
      {:ok, value} -> validate_isbn(value)
    end
  end
end