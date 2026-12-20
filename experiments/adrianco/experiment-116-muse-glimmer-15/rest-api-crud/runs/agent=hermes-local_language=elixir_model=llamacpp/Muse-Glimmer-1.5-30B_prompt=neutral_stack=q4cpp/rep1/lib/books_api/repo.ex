defmodule BooksApi.Repo do
  @moduledoc false
  use GenServer

  alias Exqlite.Sqlite3

  def start_link(opts) do
    db_path = Keyword.fetch!(opts, :db_path)
    GenServer.start_link(__MODULE__, db_path, name: __MODULE__)
  end

  # --- API ---

  def query(sql, params \\ []) do
    GenServer.call(__MODULE__, {:query, sql, params}, 15_000)
  end

  def execute(sql, params \\ []) do
    GenServer.call(__MODULE__, {:execute, sql, params}, 15_000)
  end

  def insert(sql, params) do
    GenServer.call(__MODULE__, {:insert, sql, params}, 15_000)
  end

  @impl true
  def init(db_path) do
    File.mkdir_p!(Path.dirname(Path.absname(db_path)))
    {:ok, conn} = Sqlite3.open(db_path)

    :ok = Sqlite3.execute(conn, "PRAGMA journal_mode=WAL;")
    :ok = Sqlite3.execute(conn, "PRAGMA foreign_keys=ON;")

    :ok =
      Sqlite3.execute(
        conn,
        """
        CREATE TABLE IF NOT EXISTS books (
          id INTEGER PRIMARY KEY AUTOINCREMENT,
          title TEXT NOT NULL,
          author TEXT NOT NULL,
          year INTEGER,
          isbn TEXT
        )
        """
      )

    {:ok, conn}
  end

  @impl true
  def handle_call({:query, sql, params}, _from, conn) do
    {:reply, query_all(conn, sql, params), conn}
  end

  def handle_call({:execute, sql, params}, _from, conn) do
    {:reply, execute_params(conn, sql, params), conn}
  end

  def handle_call({:insert, sql, params}, _from, conn) do
    result =
      case execute_params(conn, sql, params) do
        :ok ->
          case Sqlite3.last_insert_rowid(conn) do
            {:ok, id} -> {:ok, id}
            other -> {:error, other}
          end

        error ->
          error
      end

    {:reply, result, conn}
  end

  def handle_call({:close}, _from, conn) do
    :ok = Sqlite3.close(conn)
    {:stop, :normal, :ok, conn}
  end

  @impl true
  def terminate(_reason, conn) do
    try do
      Sqlite3.close(conn)
    rescue
      _ -> :ok
    end

    :ok
  end

  defp execute_params(conn, sql, params) do
    if params == [] do
      Sqlite3.execute(conn, sql)
    else
      case Sqlite3.prepare(conn, sql) do
        {:ok, stmt} ->
          try do
            :ok = Sqlite3.bind(stmt, params)
            result = Sqlite3.step(conn, stmt)

            case result do
              :done -> :ok
              {:row, _} -> :ok
              {:error, _} = err -> err
            end
          rescue
            e -> {:error, Exception.message(e)}
          after
            Sqlite3.release(conn, stmt)
          end

        {:error, _} = err ->
          err
      end
    end
  end

  defp query_all(conn, sql, params) do
    case Sqlite3.prepare(conn, sql) do
      {:ok, stmt} ->
        try do
          if params != [] do
            :ok = Sqlite3.bind(stmt, params)
          end

          {:ok, cols} = Sqlite3.columns(conn, stmt)
          rows = collect_rows(conn, stmt, [])
          {:ok, Enum.map(rows, &Map.new(Enum.zip(cols, &1)))}
        rescue
          e -> {:error, Exception.message(e)}
        after
          Sqlite3.release(conn, stmt)
        end

      {:error, _} = err ->
        err
    end
  end

  defp collect_rows(conn, stmt, acc) do
    case Sqlite3.step(conn, stmt) do
      {:row, row} -> collect_rows(conn, stmt, [row | acc])
      :done -> Enum.reverse(acc)
      {:error, _} = err -> err
    end
  end
end
