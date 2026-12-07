defmodule BooksAPI.Books do
  @moduledoc """
  The book collection context: input validation plus CRUD operations on top
  of `BooksAPI.Repo`.

  Functions accept plain string-keyed maps (the shape JSON decoding produces)
  and report failures as tagged tuples instead of raising:

    * `{:ok, term}` — success
    * `{:error, :invalid, message}` — input failed validation (HTTP 400)
    * `{:error, :not_found}` — no book with that id (HTTP 404)
    * `{:error, {:storage, reason}}` — database error (HTTP 500)

  ## Validation rules

    * `title` and `author` are required, non-empty strings (trimmed).
    * `year` is optional; integers are accepted as-is, integer-valued floats
      and numeric strings are coerced, anything else is rejected.
    * `isbn` is optional; strings are trimmed, `null`/empty clears the field.
    * Unknown fields are ignored.
  """

  alias BooksAPI.Repo

  @doc """
  Create a book from a string-keyed map of parameters.

  Returns `{:ok, book}` where `book` includes the generated `:id`.
  """
  def create_book(params) when is_map(params) do
    with {:ok, attrs} <- validate(params) do
      Repo.insert_book(attrs)
    end
  end

  def create_book(_params), do: {:error, :invalid, "params must be a map"}

  @doc """
  List all books, optionally filtered by author (case-insensitive substring
  match). A `nil` or blank filter lists every book.
  """
  def list_books(author_filter \\ nil)

  def list_books(nil), do: Repo.list_books()

  def list_books(""), do: Repo.list_books()

  def list_books(author) when is_binary(author) do
    case String.trim(author) do
      "" -> Repo.list_books()
      trimmed -> Repo.list_books_by_author(trimmed)
    end
  end

  def list_books(_other), do: Repo.list_books()

  @doc "Fetch a single book by positive integer id."
  def get_book(id) when is_integer(id) and id > 0, do: Repo.get_book(id)
  def get_book(_id), do: {:error, :invalid, "id must be a positive integer"}

  @doc """
  Update a book. Only keys present in `params` are changed: omitted fields
  keep their current values and an explicit `null` clears an optional field.
  `title` and `author` must remain valid after the merge.

  Returns the updated book, or `{:error, :not_found}` when the id does not
  exist.
  """
  def update_book(id, params) when is_integer(id) and id > 0 and is_map(params) do
    with {:ok, existing} <- Repo.get_book(id),
         merged = %{
           "title" => Map.get(params, "title", existing.title),
           "author" => Map.get(params, "author", existing.author),
           "year" => Map.get(params, "year", existing.year),
           "isbn" => Map.get(params, "isbn", existing.isbn)
         },
         {:ok, attrs} <- validate(merged) do
      Repo.update_book(id, attrs)
    end
  end

  def update_book(id, _params) when is_integer(id) and id > 0,
    do: {:error, :invalid, "params must be a map"}

  def update_book(_id, _params), do: {:error, :invalid, "id must be a positive integer"}

  @doc """
  Delete a book. Returns the deleted book, or `{:error, :not_found}` when
  the id does not exist.
  """
  def delete_book(id) when is_integer(id) and id > 0 do
    with {:ok, book} <- Repo.get_book(id) do
      case Repo.delete_book(id) do
        :ok -> {:ok, book}
        {:error, _reason} = error -> error
      end
    end
  end

  def delete_book(_id), do: {:error, :invalid, "id must be a positive integer"}

  ## Validation

  defp validate(params) do
    with {:ok, title} <- required_string(params, "title"),
         {:ok, author} <- required_string(params, "author"),
         {:ok, year} <- optional_year(params["year"]),
         {:ok, isbn} <- optional_string(params["isbn"], "isbn") do
      {:ok, %{title: title, author: author, year: year, isbn: isbn}}
    end
  end

  defp required_string(params, field) do
    case Map.fetch(params, field) do
      :error ->
        {:error, :invalid, "#{field} is required"}

      {:ok, value} when is_binary(value) ->
        trimmed = String.trim(value)

        if trimmed == "" do
          {:error, :invalid, "#{field} must be a non-empty string"}
        else
          {:ok, trimmed}
        end

      {:ok, _value} ->
        {:error, :invalid, "#{field} must be a string"}
    end
  end

  defp optional_year(nil), do: {:ok, nil}
  defp optional_year(value) when is_integer(value), do: {:ok, value}

  defp optional_year(value) when is_float(value) do
    if value == :math.floor(value) do
      {:ok, trunc(value)}
    else
      {:error, :invalid, "year must be an integer"}
    end
  end

  defp optional_year(value) when is_binary(value) do
    case Integer.parse(value) do
      {year, ""} -> {:ok, year}
      _ -> {:error, :invalid, "year must be an integer"}
    end
  end

  defp optional_year(_value), do: {:error, :invalid, "year must be an integer"}

  defp optional_string(nil, _field), do: {:ok, nil}

  defp optional_string(value, _field) when is_binary(value) do
    case String.trim(value) do
      "" -> {:ok, nil}
      trimmed -> {:ok, trimmed}
    end
  end

  defp optional_string(_value, field), do: {:error, :invalid, "#{field} must be a string"}
end
