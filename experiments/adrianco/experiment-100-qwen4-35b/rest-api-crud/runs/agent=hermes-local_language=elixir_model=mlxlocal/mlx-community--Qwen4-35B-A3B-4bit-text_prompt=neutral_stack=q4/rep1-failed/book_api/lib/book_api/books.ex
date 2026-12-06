defmodule BookApi.Books do
  @moduledoc """
  The books context: CRUD operations plus input validation.

  Every function returns `{:ok, value}` / `{:ok, value, msg}` on success and
  `{:error, reason}` on failure. The router turns those into HTTP responses.
  """

  alias BookApi.DB

  @select """
  SELECT id, title, author, year, isbn, inserted_at, updated_at FROM books
  """

  @doc "List all books, ordered by id."
  def list do
    query_all(@select <> " ORDER BY id")
  end

  @doc """
  List books whose author matches `author` (case-insensitive, partial match).
  """
  def list_by_author(author) when is_binary(author) do
    sql = @select <> " WHERE LOWER(author) LIKE ? ORDER BY id"
    query_all(sql, ["%" <> String.downcase(author) <> "%"])
  end

  @doc "Fetch a single book by id. Returns `{:error, :not_found}` when missing."
  def get(id) when is_integer(id) do
    case DB.query(@select <> " WHERE id = ?", [id]) do
      {:ok, [row | _]} -> {:ok, row_to_book(row)}
      {:ok, []} -> {:error, :not_found}
      {:error, reason} -> {:error, reason}
    end
  end

  def get(_), do: {:error, :invalid_id}

  @doc "Create a book. `title` and `author` are required; `year`/`isbn` optional."
  def create(attrs) do
    with {:ok, params} <- validate(attrs) do
      sql = """
      INSERT INTO books (title, author, year, isbn, inserted_at, updated_at)
      VALUES (?, ?, ?, ?, datetime('now'), datetime('now'))
      """

      case DB.execute(sql, params) do
        {:ok, _changes} -> get(last_id())
        {:error, reason} -> {:error, reason}
      end
    end
  end

  @doc "Update a book. `title` and `author` are required; `year`/`isbn` optional."
  def update(id, attrs) when is_integer(id) do
    with {:ok, params} <- validate(attrs) do
      sql = """
      UPDATE books
      SET title = ?, author = ?, year = ?, isbn = ?, updated_at = datetime('now')
      WHERE id = ?
      """

      case DB.execute(sql, params ++ [id]) do
        {:ok, 0} -> {:error, :not_found}
        {:ok, _changes} -> get(id)
        {:error, reason} -> {:error, reason}
      end
    end
  end

  def update(_, _), do: {:error, :invalid_id}

  @doc "Delete a book. Returns `{:error, :not_found}` when missing."
  def delete(id) when is_integer(id) do
    case DB.execute("DELETE FROM books WHERE id = ?", [id]) do
      {:ok, 0} -> {:error, :not_found}
      {:ok, _changes} -> {:ok, :deleted}
      {:error, reason} -> {:error, reason}
    end
  end

  def delete(_), do: {:error, :invalid_id}

  # --- Helpers ----------------------------------------------------------------

  defp query_all(sql, params \\ []) do
    case DB.query(sql, params) do
      {:ok, rows} -> {:ok, Enum.map(rows, &row_to_book/1)}
      {:error, reason} -> {:error, reason}
    end
  end

  defp row_to_book(row) do
    row
    |> Enum.zip([:id, :title, :author, :year, :isbn, :inserted_at, :updated_at])
    |> Map.new()
  end

  defp last_id do
    case DB.last_insert_rowid() do
      id when is_integer(id) -> id
      _ -> nil
    end
  end

  # --- Validation ---------------------------------------------------------------

  defp validate(attrs) do
    with {:ok, title} <- fetch_required(attrs, "title"),
         {:ok, author} <- fetch_required(attrs, "author"),
         {:ok, year} <- fetch_optional(attrs, "year"),
         {:ok, isbn} <- fetch_optional(attrs, "isbn") do
      {:ok, [title, author, year, isbn]}
    end
  end

  defp fetch_required(attrs, key) do
    case Map.fetch(attrs, key) do
      {:ok, value} when value not in [nil, ""] -> {:ok, value}
      _ -> {:error, {:missing_field, key}}
    end
  end

  defp fetch_optional(attrs, key) do
    case Map.fetch(attrs, key) do
      {:ok, value} -> {:ok, value}
      :error -> {:ok, nil}
    end
  end
end