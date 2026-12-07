defmodule BooksAPI.Repo do
  @moduledoc """
  GenServer wrapping a single `Exqlite.Sqlite3` connection.

  All SQL is serialized through this process, so the one SQLite connection
  is safely shared across concurrent requests. Multi-statement operations
  that need atomicity (insert + `last_insert_rowid`) happen inside a single
  `handle_call`, so no other writer can interleave between them.
  """
  use GenServer

  @schema """
  CREATE TABLE IF NOT EXISTS books (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL,
    author TEXT NOT NULL,
    year INTEGER,
    isbn TEXT
  )
  """

  ## Client API

  def start_link(opts) do
    db_path = Keyword.fetch!(opts, :db_path)
    GenServer.start_link(__MODULE__, db_path, name: __MODULE__)
  end

  @doc "Runs a query and returns `{:ok, rows}` where each row is a list of column values."
  def query(sql, params \\ []) do
    GenServer.call(__MODULE__, {:query, sql, params})
  end

  @doc "Runs a statement that returns no rows; `:ok` or `{:error, reason}`."
  def execute(sql, params \\ []) do
    GenServer.call(__MODULE__, {:execute, sql, params})
  end

  @doc """
  Runs an INSERT and returns `{:ok, id}` with the new row's id.

  The insert and the `last_insert_rowid` lookup happen in one call so a
  concurrent insert cannot steal the rowid.
  """
  def insert(sql, params) do
    GenServer.call(__MODULE__, {:insert, sql, params})
  end

  ## GenServer callbacks

  @impl true
  def init(db_path) do
    dir = Path.dirname(db_path)

    if dir not in ["", "."] do
      File.mkdir_p!(dir)
    end

    case Exqlite.Sqlite3.open(db_path) do
      {:ok, db} ->
        case Exqlite.Sqlite3.execute(db, @schema) do
          :ok ->
            Logger.metadata(db: db_path)
            {:ok, %{db: db, path: db_path}}

          {:error, reason} ->
            {:stop, {:schema_error, reason}}
        end

      {:error, reason} ->
        {:stop, {:open_error, reason}}
    end
  end

  @impl true
  def handle_call({:query, sql, params}, _from, state) do
    {:reply, do_query(state.db, sql, params), state}
  end

  def handle_call({:execute, sql, params}, _from, state) do
    {:reply, do_execute(state.db, sql, params), state}
  end

  def handle_call({:insert, sql, params}, _from, state) do
    {:reply, do_insert(state.db, sql, params), state}
  end

  @impl true
  def terminate(_reason, %{db: db}) do
    Exqlite.Sqlite3.close(db)
  end

  ## Internals

  defp do_query(db, sql, params) do
    case Exqlite.Sqlite3.prepare(db, sql) do
      {:ok, stmt} ->
        try do
          with :ok <- safe_bind(stmt, params) do
            fetch_rows(db, stmt, [])
          end
        after
          Exqlite.Sqlite3.close(stmt)
        end

      {:error, reason} ->
        {:error, reason}
    end
  end

  defp do_execute(db, sql, params) do
    case Exqlite.Sqlite3.prepare(db, sql) do
      {:ok, stmt} ->
        try do
          with :ok <- safe_bind(stmt, params) do
            case Exqlite.Sqlite3.step(db, stmt) do
              :done -> :ok
              {:error, reason} -> {:error, reason}
              _other -> {:error, :unexpected_step_result}
            end
          end
        after
          Exqlite.Sqlite3.close(stmt)
        end

      {:error, reason} ->
        {:error, reason}
    end
  end

  defp do_insert(db, sql, params) do
    case do_execute(db, sql, params) do
      :ok ->
        case Exqlite.Sqlite3.last_insert_rowid(db) do
          {:ok, id} -> {:ok, id}
          {:error, reason} -> {:error, reason}
        end

      {:error, reason} ->
        {:error, reason}
    end
  end

  defp fetch_rows(db, stmt, acc) do
    case Exqlite.Sqlite3.step(db, stmt) do
      {:row, row} -> fetch_rows(db, stmt, [row | acc])
      :done -> {:ok, Enum.reverse(acc)}
      {:error, reason} -> {:error, reason}
      :busy -> {:error, :busy}
    end
  end

  # exqlite's bind/2 raises ArgumentError on parameter-count or type
  # mismatches; convert those into tagged errors instead of crashing the
  # Repo process.
  defp safe_bind(stmt, params) do
    try do
      Exqlite.Sqlite3.bind(stmt, params)
    rescue
      error -> {:error, {:bind_error, Exception.message(error)}}
    end
  end
end