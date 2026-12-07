defmodule BooksAPI.Repo do
  @moduledoc """
  A minimal repository wrapping a single SQLite connection.

  One GenServer owns the one `Exqlite.Sqlite3` connection and every statement
  is serialized through it, which keeps database access simple and free of
  contention. The `books` table is created (if missing) on startup.
  """

  use GenServer
  require Logger

  # --- Client API ---

  @doc """
  Starts the repository.

  ## Options

    * `:db_path` - path to the SQLite database file. Defaults to the
      `:db_path` value in the `:books_api` application environment.
  """
  def start_link(opts \\ []) do
    db_path = Keyword.get(opts, :db_path) || Application.get_env(:books_api, :db_path)

    if is_nil(db_path) do
      raise ArgumentError,
            ":db_path must be given (option or :books_api application env)"
    end

    GenServer.start_link(__MODULE__, db_path, name: __MODULE__)
  end

  @doc """
  Runs a query and returns `{:ok, rows}` where `rows` is a list of rows
  (each row a list of column values), or `{:error, reason}`.
  """
  def query(sql, params \\ []) do
    GenServer.call(__MODULE__, {:query, sql, params})
  end

  @doc """
  Runs a statement that returns no rows; `:ok` or `{:error, reason}`.
  """
  def execute(sql, params \\ []) do
    GenServer.call(__MODULE__, {:execute, sql, params})
  end

  # --- Server callbacks ---

  @impl true
  def init(db_path) do
    :ok = File.mkdir_p!(Path.dirname(db_path))

    case Exqlite.Sqlite3.open(db_path) do
      {:ok, db} ->
        case Exqlite.Sqlite3.execute(db, schema_sql()) do
          :ok ->
            Logger.debug("opened SQLite database at #{db_path}")
            {:ok, %{db: db, path: db_path}}

          {:error, reason} ->
            _ = Exqlite.Sqlite3.close(db)
            {:stop, {:schema_init_failed, reason}}
        end

      {:error, reason} ->
        {:stop, {:database_open_failed, reason}}
    end
  end

  @impl true
  def handle_call({:query, sql, params}, _from, state) do
    {:reply, do_query(state.db, sql, params), state}
  end

  def handle_call({:execute, sql, params}, _from, state) do
    {:reply, do_execute(state.db, sql, params), state}
  end

  # --- Helpers ---

  defp schema_sql do
    """
    CREATE TABLE IF NOT EXISTS books (
      id INTEGER PRIMARY KEY AUTOINCREMENT,
      title TEXT NOT NULL,
      author TEXT NOT NULL,
      year INTEGER,
      isbn TEXT
    );
    """
  end

  defp do_query(db, sql, params) do
    with_statement(db, sql, params, fn stmt -> fetch_all(db, stmt, []) end)
  end

  defp do_execute(db, sql, params) do
    with_statement(db, sql, params, fn stmt -> step_until_done(db, stmt) end)
  end

  defp with_statement(db, sql, params, fun) do
    case Exqlite.Sqlite3.prepare(db, sql) do
      {:ok, stmt} ->
        try do
          bind_result =
            if params == [] do
              :ok
            else
              Exqlite.Sqlite3.bind(stmt, params)
            end

          case bind_result do
            :ok -> fun.(stmt)
            {:error, reason} -> {:error, {:bind_failed, reason}}
          end
        after
          _ = Exqlite.Sqlite3.close(stmt)
        end

      {:error, reason} ->
        {:error, {:prepare_failed, reason}}
    end
  end

  defp fetch_all(db, stmt, acc) do
    case Exqlite.Sqlite3.step(db, stmt) do
      {:row, row} -> fetch_all(db, stmt, [row | acc])
      :done -> {:ok, Enum.reverse(acc)}
      {:error, reason} -> {:error, {:step_failed, reason}}
    end
  end

  defp step_until_done(db, stmt) do
    case Exqlite.Sqlite3.step(db, stmt) do
      {:row, _row} -> step_until_done(db, stmt)
      :done -> :ok
      {:error, reason} -> {:error, {:step_failed, reason}}
    end
  end
end
