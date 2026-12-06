defmodule BookApi.Store do
  @moduledoc """
  Owns the SQLite database and exposes the book CRUD operations.

  A single `Exqlite` connection is opened at startup and owned by this
  GenServer; every read and write goes through a `GenServer.call`, so all
  database access is serialised by this one process. That keeps writes
  conflict-free and makes check-then-write sequences (update, delete)
  race-free, since the check and the write happen back to back on the same
  connection.

  The schema is created automatically on startup when it does not exist yet,
  so pointing the store at a fresh file is all it takes to get going.
  """

  use GenServer
  require Logger

  alias BookApi.Book

  @type book :: Book.t()

  @select_books_sql """
  SELECT id, title, author, year, isbn, inserted_at, updated_at FROM books
  """

  @schema_statements [
    """
    CREATE TABLE IF NOT EXISTS books (
      id          INTEGER PRIMARY KEY AUTOINCREMENT,
      title       TEXT NOT NULL,
      author      TEXT NOT NULL,
      year        INTEGER,
      isbn        TEXT,
      inserted_at TEXT NOT NULL,
      updated_at  TEXT NOT NULL
    )
    """,
    "CREATE INDEX IF NOT EXISTS idx_books_author ON books(author)"
  ]

  ## Client API

  @doc """
  Starts the store, registered as `BookApi.Store`.

  ## Options

    * `:db_path` — path of the SQLite file. Defaults to the `:book_api`
      application env key `:db_path` (which itself defaults to `"books.db"`).
  """
  @spec start_link(keyword()) :: GenServer.on_start()
  def start_link(opts \\ []) do
    GenServer.start_link(__MODULE__, opts, name: __MODULE__)
  end

  @doc """
  Lists all books, optionally filtered to authors containing `author_filter`
  (case-insensitive substring match). Pass `nil` for no filter.
  """
  @spec list_books(String.t() | nil) :: {:ok, [book()]} | {:error, term()}
  def list_books(author_filter \\ nil) do
    GenServer.call(__MODULE__, {:list, author_filter})
  end

  @doc "Fetches one book by id, or `{:error, :not_found}`."
  @spec get_book(pos_integer()) :: {:ok, book()} | {:error, :not_found | term()}
  def get_book(id) do
    GenServer.call(__MODULE__, {:get, id})
  end

  @doc """
  Inserts a book and returns it with its new id and timestamps.

  `params` must contain `:title` and `:author`, and may contain `:year` and
  `:isbn` — the shape produced by `BookApi.Book.validate/2`.
  """
  @spec create_book(map()) :: {:ok, book()} | {:error, term()}
  def create_book(params) do
    GenServer.call(__MODULE__, {:create, params})
  end

  @doc """
  Updates only the fields present in `params`; everything else keeps its
  current value. Returns the updated book or `{:error, :not_found}`.
  """
  @spec update_book(pos_integer(), map()) :: {:ok, book()} | {:error, :not_found | term()}
  def update_book(id, params) do
    GenServer.call(__MODULE__, {:update, id, params})
  end

  @doc "Deletes a book by id. Returns `:ok` or `{:error, :not_found}`."
  @spec delete_book(pos_integer()) :: :ok | {:error, :not_found | term()}
  def delete_book(id) do
    GenServer.call(__MODULE__, {:delete, id})
  end

  @doc "Pings the database (`SELECT 1`) so health checks can verify liveness."
  @spec ping() :: :ok | {:error, term()}
  def ping do
    GenServer.call(__MODULE__, :ping)
  end

  ## GenServer callbacks

  @impl true
  def init(opts) do
    path = Keyword.get(opts, :db_path) || Application.get_env(:book_api, :db_path, "books.db")

    case Exqlite.Sqlite3.open(path) do
      {:ok, db} ->
        case migrate(db) do
          :ok ->
            Logger.debug("BookApi.Store: opened SQLite database at #{path}")
            {:ok, %{db: db, path: path}}

          {:error, reason} ->
            Logger.error("BookApi.Store: migration failed for #{path}: #{inspect(reason)}")

            {:stop, {:migration_failed, reason}}
        end

      {:error, reason} ->
        Logger.error(
          "BookApi.Store: could not open SQLite database at #{path}: #{inspect(reason)}"
        )

        {:stop, {:database_open_failed, reason}}
    end
  end

  @impl true
  def terminate(_reason, %{db: db}) do
    _ = Exqlite.Sqlite3.close(db)
    :ok
  end

  @impl true
  def handle_call({:list, author_filter}, _from, state) do
    {sql, params} = list_query(author_filter)

    result =
      case query(state.db, sql, params) do
        {:ok, rows} -> {:ok, Enum.map(rows, &row_to_book/1)}
        {:error, reason} -> {:error, reason}
      end

    {:reply, result, state}
  end

  @impl true
  def handle_call({:get, id}, _from, state) do
    {:reply, fetch_book(state.db, id), state}
  end

  @impl true
  def handle_call({:create, params}, _from, state) do
    now = now_iso()

    sql =
      "INSERT INTO books (title, author, year, isbn, inserted_at, updated_at) " <>
        "VALUES (?, ?, ?, ?, ?, ?)"

    insert_params = [
      Map.fetch!(params, :title),
      Map.fetch!(params, :author),
      Map.get(params, :year),
      Map.get(params, :isbn),
      now,
      now
    ]

    with {:ok, id} <- insert(state.db, sql, insert_params),
         {:ok, book} <- fetch_book(state.db, id) do
      {:reply, {:ok, book}, state}
    else
      {:error, reason} -> {:reply, {:error, reason}, state}
    end
  end

  @impl true
  def handle_call({:update, id, params}, _from, state) do
    result =
      with {:ok, _existing} <- fetch_book(state.db, id),
           :ok <- apply_update(state.db, id, params) do
        fetch_book(state.db, id)
      end

    {:reply, result, state}
  end

  @impl true
  def handle_call({:delete, id}, _from, state) do
    result =
      with {:ok, _book} <- fetch_book(state.db, id),
           :ok <- execute(state.db, "DELETE FROM books WHERE id = ?", [id]) do
        :ok
      end

    {:reply, result, state}
  end

  @impl true
  def handle_call(:ping, _from, state) do
    case query(state.db, "SELECT 1", []) do
      {:ok, _rows} -> {:reply, :ok, state}
      {:error, reason} -> {:reply, {:error, reason}, state}
    end
  end

  ## Private — schema and queries

  defp migrate(db) do
    Enum.reduce_while(@schema_statements, :ok, fn sql, :ok ->
      case Exqlite.Sqlite3.execute(db, sql) do
        :ok -> {:cont, :ok}
        {:error, reason} -> {:halt, {:error, reason}}
      end
    end)
  end

  defp list_query(nil), do: {@select_books_sql, []}

  defp list_query(author) when is_binary(author) do
    {@select_books_sql <> " WHERE lower(author) LIKE ? ESCAPE '\\'", [like_pattern(author)]}
  end

  # Builds a LIKE pattern for case-insensitive substring matching, escaping
  # LIKE wildcards so that user input is always matched literally.
  defp like_pattern(filter) do
    escaped =
      filter
      |> String.downcase()
      |> String.replace("\\", "\\\\")
      |> String.replace("%", "\\%")
      |> String.replace("_", "\\_")

    "%" <> escaped <> "%"
  end

  defp fetch_book(db, id) do
    case query(db, @select_books_sql <> " WHERE id = ?", [id]) do
      {:ok, [row]} -> {:ok, row_to_book(row)}
      {:ok, []} -> {:error, :not_found}
      {:error, reason} -> {:error, reason}
    end
  end

  defp row_to_book([id, title, author, year, isbn, inserted_at, updated_at]) do
    %Book{
      id: id,
      title: title,
      author: author,
      year: year,
      isbn: isbn,
      inserted_at: inserted_at,
      updated_at: updated_at
    }
  end

  ## Private — writes

  defp apply_update(_db, _id, params) when map_size(params) == 0, do: :ok

  defp apply_update(db, id, params) do
    {assignments, values} =
      Enum.reduce(params, {[], []}, fn {field, value}, {assignments, values} ->
        {[column_for(field) <> " = ?" | assignments], [value | values]}
      end)

    sql =
      "UPDATE books SET " <>
        Enum.join(assignments, ", ") <>
        ", updated_at = ? WHERE id = ?"

    execute(db, sql, values ++ [now_iso(), id])
  end

  # Only known columns can ever end up in SQL; anything else is a programmer
  # error and should blow up loudly rather than interpolate arbitrary text.
  defp column_for(:title), do: "title"
  defp column_for(:author), do: "author"
  defp column_for(:year), do: "year"
  defp column_for(:isbn), do: "isbn"

  defp now_iso do
    DateTime.utc_now() |> DateTime.to_iso8601()
  end

  ## Private — statement helpers

  # Runs a parameterised statement that returns no rows (INSERT/UPDATE/DELETE).
  defp execute(db, sql, params) do
    case Exqlite.Sqlite3.prepare(db, sql) do
      {:ok, stmt} ->
        result =
          with :ok <- Exqlite.Sqlite3.bind(stmt, params),
               :done <- step_once(db, stmt) do
            :ok
          end

        _ = Exqlite.Sqlite3.release(db, stmt)
        result

      {:error, reason} ->
        {:error, {:sqlite_prepare_failed, reason}}
    end
  end

  # Runs an INSERT and returns the new row's id.
  defp insert(db, sql, params) do
    case Exqlite.Sqlite3.prepare(db, sql) do
      {:ok, stmt} ->
        result =
          with :ok <- Exqlite.Sqlite3.bind(stmt, params),
               :done <- step_once(db, stmt) do
            Exqlite.Sqlite3.last_insert_rowid(db)
          end

        _ = Exqlite.Sqlite3.release(db, stmt)
        result

      {:error, reason} ->
        {:error, {:sqlite_prepare_failed, reason}}
    end
  end

  # Runs a query and returns {:ok, rows} where each row is the list of column
  # values, or {:error, reason}.
  defp query(db, sql, params) do
    case Exqlite.Sqlite3.prepare(db, sql) do
      {:ok, stmt} ->
        result =
          with :ok <- Exqlite.Sqlite3.bind(stmt, params) do
            Exqlite.Sqlite3.fetch_all(db, stmt)
          end

        _ = Exqlite.Sqlite3.release(db, stmt)
        result

      {:error, reason} ->
        {:error, {:sqlite_prepare_failed, reason}}
    end
  end

  # A single connection never contends with itself, so :busy should not
  # happen — but if it ever does, surface it as an error instead of leaking
  # the bare atom out of a `with`.
  defp step_once(db, stmt) do
    case Exqlite.Sqlite3.step(db, stmt) do
      :busy -> {:error, :database_busy}
      other -> other
    end
  end
end
