defmodule BooksAPI.Books do
  @moduledoc """
  Book CRUD operations with input validation.

  All functions return tagged tuples:

    * `{:ok, value}` on success
    * `{:error, {:invalid, message}}` when input fails validation
    * `{:error, :not_found}` when a book id does not exist
    * `{:error, reason}` for storage-level failures
  """

  alias BooksAPI.Repo

  @select_columns "id, title, author, year, isbn"

  @doc """
  Lists books ordered by id.

  Options:

    * `:author` - restrict to books whose author contains the given string
      (case-insensitive substring match). `nil`, empty, or blank values
      list every book. LIKE wildcards (`%`, `_`) in the filter are matched
      literally.
  """
  def list_books(opts \\ []) do
    case normalize_author_filter(Keyword.get(opts, :author)) do
      nil -> query_books(nil)
      filter -> query_books(filter)
    end
  end

  @doc "Fetches a single book by id, or `{:error, :not_found}`."
  def get_book(id) when is_integer(id) do
    sql = "SELECT #{@select_columns} FROM books WHERE id = ?"

    case Repo.query(sql, [id]) do
      {:ok, [row | _]} -> {:ok, row_to_book(row)}
      {:ok, []} -> {:error, :not_found}
      {:error, reason} -> {:error, reason}
    end
  end

  @doc """
  Creates a book.

  `title` and `author` are required (non-blank strings). `year` and `isbn`
  are optional; a numeric-string year is coerced to an integer and an
  integer isbn is coerced to a string.
  """
  def create_book(attrs) when is_map(attrs) do
    with {:ok, title} <- fetch_required_string(attrs, "title"),
         {:ok, author} <- fetch_required_string(attrs, "author"),
         {:ok, year} <- fetch_year(attrs),
         {:ok, isbn} <- fetch_isbn(attrs) do
      sql = "INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)"

      with {:ok, id} <- Repo.insert(sql, [title, author, year, isbn]) do
        get_book(id)
      end
    end
  end

  def create_book(_other), do: {:error, {:invalid, "payload must be a JSON object"}}

  @doc """
  Updates a book.

  `title` and `author` must be present and non-blank. `year` and `isbn`
  are merged: an omitted key keeps its current value, an explicit `null`
  clears it. Returns the updated book or `{:error, :not_found}`.
  """
  def update_book(id, attrs) when is_integer(id) and is_map(attrs) do
    with {:ok, existing} <- get_book(id),
         {:ok, title} <- fetch_required_string(attrs, "title"),
         {:ok, author} <- fetch_required_string(attrs, "author"),
         {:ok, year} <- fetch_updated_field(attrs, existing, "year", &coerce_year/1),
         {:ok, isbn} <- fetch_updated_field(attrs, existing, "isbn", &coerce_isbn/1) do
      sql = "UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?"

      with :ok <- Repo.execute(sql, [title, author, year, isbn, id]) do
        get_book(id)
      end
    end
  end

  def update_book(_id, _attrs), do: {:error, {:invalid, "payload must be a JSON object"}}

  @doc "Deletes a book, returning the deleted book or `{:error, :not_found}`."
  def delete_book(id) when is_integer(id) do
    with {:ok, book} <- get_book(id),
         :ok <- Repo.execute("DELETE FROM books WHERE id = ?", [id]) do
      {:ok, book}
    end
  end

  ## Queries

  defp query_books(nil) do
    sql = "SELECT #{@select_columns} FROM books ORDER BY id"

    with {:ok, rows} <- Repo.query(sql) do
      {:ok, Enum.map(rows, &row_to_book/1)}
    end
  end

  defp query_books(filter) do
    sql =
      "SELECT #{@select_columns} FROM books " <>
        "WHERE LOWER(author) LIKE ? ESCAPE '\\' ORDER BY id"

    pattern = "%" <> escape_like(String.downcase(filter)) <> "%"

    with {:ok, rows} <- Repo.query(sql, [pattern]) do
      {:ok, Enum.map(rows, &row_to_book/1)}
    end
  end

  # Repeated query params arrive as lists; anything non-scalar is ignored.
  defp normalize_author_filter(value) when is_binary(value) do
    case String.trim(value) do
      "" -> nil
      trimmed -> trimmed
    end
  end

  defp normalize_author_filter([first | _]) when is_binary(first), do: normalize_author_filter(first)
  defp normalize_author_filter(_other), do: nil

  # Escape LIKE metadata so user input matches literally. Backslash first,
  # then the wildcard characters it escapes.
  defp escape_like(filter) do
    filter
    |> String.replace("\\", "\\\\")
    |> String.replace("%", "\\%")
    |> String.replace("_", "\\_")
  end

  defp row_to_book([id, title, author, year, isbn]) do
    %{
      "id" => id,
      "title" => title,
      "author" => author,
      "year" => year,
      "isbn" => isbn
    }
  end

  ## Validation helpers

  defp fetch_required_string(attrs, key) do
    case Map.fetch(attrs, key) do
      :error ->
        {:error, {:invalid, "#{key} is required"}}

      {:ok, nil} ->
        {:error, {:invalid, "#{key} is required"}}

      {:ok, value} when is_binary(value) ->
        if String.trim(value) == "" do
          {:error, {:invalid, "#{key} is required"}}
        else
          {:ok, value}
        end

      {:ok, _other} ->
        {:error, {:invalid, "#{key} must be a string"}}
    end
  end

  defp fetch_year(attrs) do
    case Map.get(attrs, "year") do
      nil -> {:ok, nil}
      value -> coerce_year(value)
    end
  end

  defp fetch_isbn(attrs) do
    case Map.get(attrs, "isbn") do
      nil -> {:ok, nil}
      value -> coerce_isbn(value)
    end
  end

  # For PUT: an omitted key keeps the stored value, an explicit null clears it.
  defp fetch_updated_field(attrs, existing, key, coerce) do
    case Map.fetch(attrs, key) do
      :error -> {:ok, Map.get(existing, key)}
      {:ok, nil} -> {:ok, nil}
      {:ok, value} -> coerce.(value)
    end
  end

  defp coerce_year(year) when is_integer(year), do: {:ok, year}

  defp coerce_year(year) when is_binary(year) do
    case Integer.parse(String.trim(year)) do
      {int, ""} -> {:ok, int}
      _other -> {:error, {:invalid, "year must be an integer"}}
    end
  end

  defp coerce_year(_other), do: {:error, {:invalid, "year must be an integer"}}

  defp coerce_isbn(isbn) when is_binary(isbn), do: {:ok, isbn}
  defp coerce_isbn(isbn) when is_integer(isbn), do: {:ok, Integer.to_string(isbn)}
  defp coerce_isbn(_other), do: {:error, {:invalid, "isbn must be a string"}}
end