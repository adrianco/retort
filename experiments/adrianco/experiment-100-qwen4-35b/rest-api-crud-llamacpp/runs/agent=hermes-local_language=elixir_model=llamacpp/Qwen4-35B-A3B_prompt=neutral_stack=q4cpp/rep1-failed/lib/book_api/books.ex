defmodule BookApi.Books do
  @moduledoc """
  The book collection boundary: listing, fetching, creating, updating and
  deleting books, plus input validation via `BookApi.Book`.

  All functions return tagged tuples so the HTTP layer can map outcomes to
  status codes without knowing anything about SQL:

    * `{:ok, term}`                 — success
    * `{:error, :validation, errs}` — input failed validation
    * `{:error, :not_found}`        — no such book
    * `{:error, reason}`            — any other (storage) failure
  """

  alias BookApi.{Book, Repo}

  @columns "id, title, author, year, isbn"
  @select "SELECT #{@columns} FROM books"

  @doc """
  Lists books ordered by id, optionally filtered by author.

  The `:author` filter is a case-insensitive substring match. `nil` or an
  empty string means "no filter".
  """
  @spec list(keyword()) :: {:ok, [Book.t()]} | {:error, term()}
  def list(opts \\ []) do
    {where, params} = author_condition(Keyword.get(opts, :author))

    case Repo.query(@select <> where <> " ORDER BY id", params) do
      {:ok, rows} -> {:ok, Enum.map(rows, &Book.from_row/1)}
      {:error, reason} -> {:error, reason}
    end
  end

  @doc "Fetches a single book by its integer id."
  @spec get(integer()) :: {:ok, Book.t()} | {:error, :not_found} | {:error, term()}
  def get(id) do
    case Repo.query(@select <> " WHERE id = ?1", [id]) do
      {:ok, [row]} -> {:ok, Book.from_row(row)}
      {:ok, []} -> {:error, :not_found}
      {:error, reason} -> {:error, reason}
    end
  end

  @doc """
  Creates a book from the given params.

  `:title` and `:author` are required. Returns the created `%Book{}`.
  """
  @spec create(map()) ::
          {:ok, Book.t()} | {:error, :validation, map()} | {:error, term()}
  def create(params) do
    with {:ok, attrs} <- Book.cast_create(params) do
      sql = """
      INSERT INTO books (title, author, year, isbn)
      VALUES (?1, ?2, ?3, ?4)
      RETURNING #{@columns}
      """

      case Repo.query(sql, [attrs.title, attrs.author, attrs.year, attrs.isbn]) do
        {:ok, [row]} -> {:ok, Book.from_row(row)}
        {:ok, []} -> {:error, :storage_error}
        {:error, reason} -> {:error, reason}
      end
    else
      {:error, errors} -> {:error, :validation, errors}
    end
  end

  @doc """
  Updates the book with the given id.

  The update merges over the current record: fields present in `params`
  replace the stored values, and fields omitted are left untouched. The
  book is therefore guaranteed to keep a valid title and author.
  """
  @spec update(integer(), map()) ::
          {:ok, Book.t()} | {:error, :not_found} | {:error, :validation, map()} | {:error, term()}
  def update(id, params) do
    with {:ok, existing} <- get(id),
         {:ok, changes} <- Book.cast_update(params) do
      merged =
        existing
        |> Book.to_attrs()
        |> Map.merge(changes)

      sql = """
      UPDATE books
      SET title = ?1, author = ?2, year = ?3, isbn = ?4
      WHERE id = ?5
      RETURNING #{@columns}
      """

      case Repo.query(sql, [merged.title, merged.author, merged.year, merged.isbn, id]) do
        {:ok, [row]} -> {:ok, Book.from_row(row)}
        {:ok, []} -> {:error, :not_found}
        {:error, reason} -> {:error, reason}
      end
    else
      {:error, :not_found} -> {:error, :not_found}
      {:error, errors} when is_map(errors) -> {:error, :validation, errors}
      {:error, reason} -> {:error, reason}
    end
  end

  @doc "Deletes the book with the given id. Returns `:ok` or `{:error, :not_found}`."
  @spec delete(integer()) :: :ok | {:error, :not_found} | {:error, term()}
  def delete(id) do
    case Repo.query("DELETE FROM books WHERE id = ?1 RETURNING id", [id]) do
      {:ok, [%{"id" => _}]} -> :ok
      {:ok, []} -> {:error, :not_found}
      {:error, reason} -> {:error, reason}
    end
  end

  # Builds the WHERE clause + params for the optional author filter.
  defp author_condition(nil), do: {"", []}

  defp author_condition(author) when is_binary(author) do
    trimmed = String.trim(author)

    if trimmed == "" do
      {"", []}
    else
      {" WHERE lower(author) LIKE ?1", ["%" <> String.downcase(trimmed) <> "%"]}
    end
  end

  defp author_condition(_other), do: {"", []}
end