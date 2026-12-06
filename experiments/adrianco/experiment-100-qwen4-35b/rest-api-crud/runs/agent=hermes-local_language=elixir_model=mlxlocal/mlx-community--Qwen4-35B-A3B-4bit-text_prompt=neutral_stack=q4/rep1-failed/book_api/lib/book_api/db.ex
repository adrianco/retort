defmodule BookApi.DB do
  @moduledoc """
  Manages the SQLite database connection and provides low-level query helpers.

  All access is serialized through a single GenServer process, which is the
  safe way to talk to SQLite (it does not support concurrent writers, and the
  underlying NIF connection is not safe to share across processes at once).
  """

  use GenServer

  alias Exqlite.Sqlite3

  # --- Public API -----------------------------------------------------------

  @doc "Start the DB server. `:path` option selects the SQLite file (default `books.db`)."
  def start_link(opts \\ []) do
    GenServer.start_link(__MODULE__, opts, name: __MODULE__)
  end

  @doc "Run a SELECT and return `{:ok, rows}` where each row is a list of column values."
  def query(sql, params \\ []) do
    GenServer.call(__MODULE__, {:query, sql, params})
  end

  @doc "Run a statement that does not return rows (INSERT/UPDATE/DELETE/DDL)."
  def execute(sql, params \\ []) do
    GenServer.call(__MODULE__, {:execute, sql, params})
  end

  @doc "Return the rowid of the most recent successful INSERT."
  def last_insert_rowid() do
    GenServer.call(__MODULE__, :last_insert_rowid)
  end

  @doc "Return the number of rows changed by the most recent write statement."
  def changes() do
    GenServer.call(__MODULE__, :changes)
  end

  # --- GenServer callbacks --------------------------------------------------

  @impl true
  def init(opts) do
    path = Keyword.get(opts, :path, default_path())

    case Sqlite3.open(path) do
      {:ok, db} ->
        case ensure_schema(db) do
          :ok -> {:ok, %{db: db, path: path}}
          {:error, reason} -> {:stop, reason}
        end

      {:error, reason} ->
        {:stop, reason}
    end
  end

  @impl true
  def handle_call({:query, sql, params}, _from, state) do
    {:reply, run_query(state.db, sql, params), state}
  end

  def handle_call({:execute, sql, params}, _from, state) do
    {:reply, run_execute(state.db, sql, params), state}
  end

  def handle_call(:last_insert_rowid, _from, state) do
    {:reply, Sqlite3.last_insert_rowid(state.db), state}
  end

  def handle_call(:changes, _from, state) do
    {:reply, Sqlite3.changes(state.db), state}
  end

  def handle_call(msg, _from, state) do
    {:reply, {:error, {:unknown_call, msg}}, state}
  end

  @impl true
  def terminate(_reason, state) do
    _ = Sqlite3.close(state.db)
    :ok
  end

  # --- Helpers ----------------------------------------------------------------

  defp default_path do
    case System.get_env("BOOK_API_DB_PATH") do
      nil -> Path.join(File.cwd!(), "books.db")
      path -> path
    end
  end

  defp ensure_schema(db) do
    sql = """
    CREATE TABLE IF NOT EXISTS books (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      title TEXT NOT NULL,
      author TEXT NOT NULL,
      year INTEGER,
      isbn TEXT,
      inserted_at TEXT NOT NULL DEFAULT (datetime('now')),
      updated_at TEXT NOT NULL DEFAULT (datetime('now'))
    );

    CREATE INDEX IF NOT EXISTS books_author_idx ON books (author);
    CREATE INDEX IF NOT EXISTS books_title_idx ON books (title);
    """

    case Sqlite3.execute(db, sql) do
      :ok -> :ok
      {:error, reason} -> {:error, reason}
    end
  end

  defp run_query(db, sql, params) do
    with {:ok, stmt} <- prepare(db, sql, params) do
      result =
        try
          collect_rows(db, stmt, [])
        after
          _ = Sqlite3.release(db, stmt)
        end

      result
    end
  end

  defp run_execute(db, sql, params) do
    case prepare(db, sql, params) do
      {:ok, stmt} ->
        result =
          try
            case Sqlite3.step(db, stmt) do
              :done -> {:ok, Sqlite3.changes(db)}
              other -> other
            end
          after
            _ = Sqlite3.release(db, stmt)
          end

        result

      {:error, reason} ->
        {:error, reason}
    end
  end

  defp prepare(db, sql, params) do
    case Sqlite3.prepare(db, sql) do
      {:ok, stmt} ->
        case Sqlite3.bind(stmt, params) do
          :ok -> {:ok, stmt}
          {:error, reason} -> {:error, reason}
        end

      {:error, reason} ->
        {:error, reason}
    end
  end

  defp collect_rows(db, stmt, acc) do
    case Sqlite3.step(db, stmt) do
      {:row, row} -> collect_rows(db, stmt, [row | acc])
      :done -> {:ok, Enum.reverse(acc)}
      {:error, reason} -> {:error, reason}
      :busy -> {:error, :busy}
    end
  end
end