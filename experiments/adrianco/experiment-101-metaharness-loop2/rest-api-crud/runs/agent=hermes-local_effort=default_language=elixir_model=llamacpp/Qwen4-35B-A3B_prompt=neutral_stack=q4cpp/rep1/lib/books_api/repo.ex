defmodule BooksAPI.Repo do
  @moduledoc """
  Minimal SQLite-backed storage layer.

  Wraps a single `Exqlite.Sqlite3` connection in a GenServer so that all
  database access is serialized through one process. The database file (and
  its schema) is created automatically on first use.

  The database file is resolved in this order:

    1. the `:db` option passed to `start_link/1`
    2. the `BOOKS_API_DB` environment variable
    3. the `:db` value in `config :books_api, BooksAPI.Repo`
    4. `"books.db"` in the current working directory
  """

  use GenServer

  require Logger

  @type book :: %{
          id: integer(),
          title: String.t(),
          author: String.t(),
          year: integer() | nil,
          isbn: String.t() | nil
        }

  @schema """
  CREATE TABLE IF NOT EXISTS books (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL,
    author TEXT NOT NULL,
    year INTEGER,
    isbn TEXT
  );
  """

  @select_book "SELECT id, title, author, year, isbn FROM books"

  ## Client API

  @doc "Start the repo. Accepts an optional `:db` keyword option (see moduledoc)."
  def start_link(opts \\ []) do
    GenServer.start_link(__MODULE__, opts, name: __MODULE__)
  end

  @doc "Insert a new book. `attrs` must have `:title`, `:author`, `:year` and `:isbn` keys."
  def insert_book(attrs), do: GenServer.call(__MODULE__, {:insert, attrs})

  @doc "Return every book, ordered by id."
  def list_books, do: GenServer.call(__MODULE__, :list)

  @doc "Return books whose author contains `author` (case-insensitive substring match)."
  def list_books_by_author(author), do: GenServer.call(__MODULE__, {:list_by_author, author})

  @doc "Fetch one book by id, or `{:error, :not_found}`."
  def get_book(id), do: GenServer.call(__MODULE__, {:get, id})

  @doc "Overwrite the stored fields of a book; returns the updated book."
  def update_book(id, attrs), do: GenServer.call(__MODULE__, {:update, id, attrs})

  @doc "Delete a book by id; returns `:ok` whether or not the id existed."
  def delete_book(id), do: GenServer.call(__MODULE__, {:delete, id})

  @doc "Drop and recreate the books table. Used by the test suite for isolation."
  def reset, do: GenServer.call(__MODULE__, :reset)

  ## GenServer callbacks

  @impl true
  def init(opts) do
    db_path = db_path(opts)

    case Exqlite.Sqlite3.open(db_path) do
      {:ok, db} ->
        case Exqlite.Sqlite3.execute(db, @schema) do
          :ok ->
            Logger.info("BooksAPI.Repo ready (sqlite database: #{db_path})")
            {:ok, %{db: db}}

          {:error, reason} ->
            {:stop, {:failed_to_apply_schema, db_path, reason}}
        end

      {:error, reason} ->
        {:stop, {:failed_to_open_database, db_path, reason}}
    end
  end

  @impl true
  def handle_call({:insert, attrs}, _from, state) do
    {:reply, do_insert(state.db, attrs), state}
  end

  def handle_call(:list, _from, state) do
    {:reply, do_list(state.db, nil), state}
  end

  def handle_call({:list_by_author, author}, _from, state) do
    {:reply, do_list(state.db, author), state}
  end

  def handle_call({:get, id}, _from, state) do
    {:reply, do_get(state.db, id), state}
  end

  def handle_call({:update, id, attrs}, _from, state) do
    {:reply, do_update(state.db, id, attrs), state}
  end

  def handle_call({:delete, id}, _from, state) do
    {:reply, do_delete(state.db, id), state}
  end

  def handle_call(:reset, _from, state) do
    result =
      with :ok <- Exqlite.Sqlite3.execute(state.db, "DROP TABLE IF EXISTS books"),
           :ok <- Exqlite.Sqlite3.execute(state.db, @schema) do
        :ok
      end

    {:reply, result, state}
  end

  ## Internal helpers

  defp db_path(opts) do
    Keyword.get_lazy(opts, :db, fn ->
      System.get_env("BOOKS_API_DB") ||
        Application.get_env(:books_api, __MODULE__, [])[:db] ||
        "books.db"
    end)
  end

  defp do_insert(db, attrs) do
    sql = "INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)"
    params = [attrs.title, attrs.author, attrs.year, attrs.isbn]

    with :ok <- run(db, sql, params) do
      case query(db, "SELECT last_insert_rowid()", []) do
        {:ok, [[id]]} -> do_get(db, id)
        _ -> {:error, {:storage, "could not determine the generated book id"}}
      end
    end
  end

  defp do_list(db, nil) do
    query(db, "#{@select_book} ORDER BY id", []) |> map_rows()
  end

  defp do_list(db, author) do
    sql = "#{@select_book} WHERE LOWER(author) LIKE ? ESCAPE '\\' ORDER BY id"
    query(db, sql, [like_pattern(author)]) |> map_rows()
  end

  defp do_get(db, id) do
    sql = "#{@select_book} WHERE id = ?"

    case query(db, sql, [id]) do
      {:ok, [row]} -> {:ok, row_to_book(row)}
      {:ok, []} -> {:error, :not_found}
      {:error, reason} -> {:error, {:storage, reason}}
    end
  end

  defp do_update(db, id, attrs) do
    sql = "UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?"
    params = [attrs.title, attrs.author, attrs.year, attrs.isbn, id]

    with :ok <- run(db, sql, params) do
      do_get(db, id)
    end
  end

  defp do_delete(db, id) do
    sql = "DELETE FROM books WHERE id = ?"

    case run(db, sql, [id]) do
      :ok -> :ok
      {:error, reason} -> {:error, {:storage, reason}}
    end
  end

  defp map_rows({:ok, rows}), do: {:ok, Enum.map(rows, &row_to_book/1)}
  defp map_rows({:error, reason}), do: {:error, {:storage, reason}}

  defp row_to_book([id, title, author, year, isbn]) do
    %{id: id, title: title, author: author, year: year, isbn: isbn}
  end

  # Builds a case-insensitive LIKE pattern, escaping LIKE wildcards in the
  # user-supplied filter so that they match literally.
  defp like_pattern(author) do
    escaped =
      author
      |> String.replace("\\", "\\\\")
      |> String.replace("%", "\\%")
      |> String.replace("_", "\\_")

    "%#{String.downcase(escaped)}%"
  end

  # Runs a statement that returns no rows (INSERT/UPDATE/DELETE/DDL).
  defp run(db, sql, params) do
    with {:ok, stmt} <- prepare(db, sql),
         :ok <- bind(stmt, params) do
      result =
        case Exqlite.Sqlite3.step(db, stmt) do
          :done -> :ok
          {:row, _row} -> :ok
          {:error, reason} -> {:error, reason}
        end

      _ = Exqlite.Sqlite3.close(stmt)
      result
    end
  end

  # Runs a query and collects every row.
  defp query(db, sql, params) do
    with {:ok, stmt} <- prepare(db, sql),
         :ok <- bind(stmt, params) do
      result = step_all(db, stmt)
      _ = Exqlite.Sqlite3.close(stmt)
      result
    end
  end

  defp prepare(db, sql) do
    case Exqlite.Sqlite3.prepare(db, sql) do
      {:ok, stmt} -> {:ok, stmt}
      {:error, reason} -> {:error, reason}
    end
  end

  defp bind(_stmt, []), do: :ok
  defp bind(stmt, params), do: Exqlite.Sqlite3.bind(stmt, params)

  defp step_all(db, stmt, acc \\ []) do
    case Exqlite.Sqlite3.step(db, stmt) do
      {:row, row} -> step_all(db, stmt, [row | acc])
      :done -> {:ok, Enum.reverse(acc)}
      {:error, reason} -> {:error, reason}
    end
  end
end
