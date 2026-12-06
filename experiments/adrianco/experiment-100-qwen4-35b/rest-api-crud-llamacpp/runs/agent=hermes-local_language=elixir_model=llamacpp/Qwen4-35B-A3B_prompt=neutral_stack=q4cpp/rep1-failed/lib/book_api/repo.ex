defmodule BookApi.Repo do
  @moduledoc """
  Owns the single SQLite connection and serialises every database access
  through one GenServer.

  Serialising through a single process keeps exqlite's connection model
  simple and avoids `SQLITE_BUSY` contention: all reads and writes are
  executed one at a time against one connection.

  The database schema is created (idempotently) when the repo starts, so
  the API is ready to use immediately. Point `:db_path` at `":memory:"`
  for an ephemeral database (used by the test suite).
  """

  use GenServer
  require Logger

  @schema """
  CREATE TABLE IF NOT EXISTS books (
    id      INTEGER PRIMARY KEY AUTOINCREMENT,
    title   TEXT    NOT NULL,
    author  TEXT    NOT NULL,
    year    INTEGER,
    isbn    TEXT
  )
  """

  ## Client API

  @doc "Starts the repo and links it to the current process."
  def start_link(opts \\ []) do
    GenServer.start_link(__MODULE__, opts, name: __MODULE__)
  end

  @doc """
  Runs a SQL statement and returns every resulting row as a map with
  string keys.

  Suitable for `SELECT` and for `INSERT`/`UPDATE`/`DELETE ... RETURNING`.
  Returns `{:ok, rows}` or `{:error, reason}`.
  """
  @spec query(String.t(), [term()]) :: {:ok, [map()]} | {:error, term()}
  def query(sql, params \\ []) do
    GenServer.call(__MODULE__, {:query, sql, params})
  end

  @doc """
  Runs a SQL statement that returns no rows (DDL, or a write whose result
  row is not needed). Returns `:ok` or `{:error, reason}`.
  """
  @spec execute(String.t(), [term()]) :: :ok | {:error, term()}
  def execute(sql, params \\ []) do
    GenServer.call(__MODULE__, {:execute, sql, params})
  end

  @doc "Removes every row from the books table. Used to isolate tests."
  @spec reset_books() :: :ok
  def reset_books do
    execute("DELETE FROM books")
  end

  ## Server callbacks

  @impl true
  def init(opts) do
    db_path =
      Keyword.get_lazy(opts, :db_path, fn ->
        Application.get_env(:book_api, :db_path, "books.db")
      end)

    with {:ok, conn} <- Exqlite.Sqlite3.open(db_path),
         :ok <- do_execute(conn, @schema, []) do
      Logger.info("BookApi.Repo connected to SQLite at #{db_path}")
      {:ok, %{conn: conn, db_path: db_path}}
    else
      {:error, reason} ->
        Logger.error("BookApi.Repo failed to initialise database at #{db_path}: #{inspect(reason)}")
        {:stop, {:failed_to_open_database, db_path, reason}}
    end
  end

  @impl true
  def handle_call({:query, sql, params}, _from, %{conn: conn} = state) do
    {:reply, do_query(conn, sql, params), state}
  end

  def handle_call({:execute, sql, params}, _from, %{conn: conn} = state) do
    {:reply, do_execute(conn, sql, params), state}
  end

  ## Internal helpers

  defp do_query(conn, sql, params) do
    with {:ok, stmt} <- Exqlite.Sqlite3.prepare(conn, sql),
         :ok <- Exqlite.Sqlite3.bind(stmt, params),
         {:ok, columns} <- Exqlite.Sqlite3.columns(conn, stmt),
         {:ok, rows} <- Exqlite.Sqlite3.fetch_all(conn, stmt) do
      {:ok, Enum.map(rows, &row_to_map(&1, columns))}
    end
  end

  defp do_execute(conn, sql, params) do
    with {:ok, stmt} <- Exqlite.Sqlite3.prepare(conn, sql),
         :ok <- Exqlite.Sqlite3.bind(stmt, params) do
      case Exqlite.Sqlite3.step(conn, stmt) do
        :done -> :ok
        {:error, reason} -> {:error, reason}
        other -> {:error, {:unexpected_step_result, other}}
      end
    end
  end

  defp row_to_map(row, columns) do
    columns
    |> Enum.zip(row)
    |> Map.new()
  end
end