defmodule BooksAPI.Repo do
  @moduledoc """
  GenServer wrapping a single Exqlite.Sqlite3 connection.
  All SQL is serialized through this process, so `last_insert_rowid`
  lookups are safe and concurrent inserts cannot steal each other's id.
  """
  use GenServer

  alias Exqlite.Sqlite3

  def start_link(opts) do
    db_path = Keyword.get(opts, :db_path) || Application.get_env(:books_api, :db_path, "books.db")
    GenServer.start_link(__MODULE__, db_path, name: Keyword.get(opts, :name, __MODULE__))
  end

  def child_spec(opts) do
    %{
      id: Keyword.get(opts, :name, __MODULE__),
      start: {__MODULE__, :start_link, [opts]},
      type: :worker
    }
  end

  # ---- public API (called by BooksAPI.Books) ----

  def all(server \\ __MODULE__), do: GenServer.call(server, :all)

  def by_author(server, filter), do: GenServer.call(server, {:by_author, filter})

  def get(server, id), do: GenServer.call(server, {:get, id})

  def insert(server, %{title: title, author: author, year: year, isbn: isbn}) do
    GenServer.call(server, {:insert, title, author, year, isbn})
  end

  def update(server, id, %{title: title, author: author, year: year, isbn: isbn}) do
    GenServer.call(server, {:update, id, title, author, year, isbn})
  end

  def delete(server, id), do: GenServer.call(server, {:delete, id})

  # ---- GenServer ----

  @impl true
  def init(db_path) do
    File.mkdir_p!(Path.dirname(Path.absname(db_path)))
    {:ok, db} = Sqlite3.open(db_path)
    :ok = Sqlite3.execute(db, "PRAGMA journal_mode = WAL;")
    :ok = Sqlite3.execute(db, "PRAGMA foreign_keys = ON;")

    :ok =
      Sqlite3.execute(
        db,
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

    {:ok, db}
  end

  @impl true
  def terminate(_reason, db) do
    Sqlite3.close(db)
    :ok
  end

  @impl true
  def handle_call(:all, _from, db) do
    {:reply, query_all(db, "SELECT id, title, author, year, isbn FROM books ORDER BY id"), db}
  end

  def handle_call({:by_author, filter}, _from, db) do
    escaped =
      filter
      |> String.replace("\\", "\\\\")
      |> String.replace("%", "\\%")
      |> String.replace("_", "\\_")

    {:reply,
     query_params(db, "SELECT id, title, author, year, isbn FROM books WHERE LOWER(author) LIKE LOWER(?) ESCAPE '\\' ORDER BY id",
       ["%" <> escaped <> "%"]), db}
  end

  def handle_call({:get, id}, _from, db) do
    case query_params(db, "SELECT id, title, author, year, isbn FROM books WHERE id = ?", [id]) do
      [book] -> {:reply, {:ok, book}, db}
      [] -> {:reply, :not_found, db}
    end
  end

  def handle_call({:insert, title, author, year, isbn}, _from, db) do
    result =
      try do
        {:ok, stmt} =
          Sqlite3.prepare(db, "INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)")

        :ok = Sqlite3.bind(stmt, [title, author, year, isbn])
        :done = Sqlite3.step(db, stmt)
        Sqlite3.release(db, stmt)
        {:ok, id} = Sqlite3.last_insert_rowid(db)
        {:ok, %{id: id, title: title, author: author, year: year, isbn: isbn}}
      rescue
        e -> {:error, Exception.message(e)}
      end

    {:reply, result, db}
  end

  def handle_call({:update, id, title, author, year, isbn}, _from, db) do
    result =
      try do
        case query_params(db, "SELECT id, title, author, year, isbn FROM books WHERE id = ?", [id]) do
          [] ->
            :not_found

          _ ->
            {:ok, stmt} =
              Sqlite3.prepare(db, "UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?")

            :ok = Sqlite3.bind(stmt, [title, author, year, isbn, id])
            :done = Sqlite3.step(db, stmt)
            Sqlite3.release(db, stmt)

            case query_params(db, "SELECT id, title, author, year, isbn FROM books WHERE id = ?", [id]) do
              [book] -> {:ok, book}
              [] -> :not_found
            end
        end
      rescue
        e -> {:error, Exception.message(e)}
      end

    {:reply, result, db}
  end

  def handle_call({:delete, id}, _from, db) do
    result =
      try do
        case query_params(db, "SELECT id, title, author, year, isbn FROM books WHERE id = ?", [id]) do
          [] ->
            :not_found

          _ ->
            {:ok, stmt} = Sqlite3.prepare(db, "DELETE FROM books WHERE id = ?")
            :ok = Sqlite3.bind(stmt, [id])
            :done = Sqlite3.step(db, stmt)
            Sqlite3.release(db, stmt)
            :ok
        end
      rescue
        e -> {:error, Exception.message(e)}
      end

    {:reply, result, db}
  end

  # ---- helpers ----

  defp query_all(db, sql) do
    {:ok, stmt} = Sqlite3.prepare(db, sql)
    rows = collect_rows(db, stmt, [])
    Sqlite3.release(db, stmt)
    rows
  end

  defp query_params(db, sql, params) do
    {:ok, stmt} = Sqlite3.prepare(db, sql)
    :ok = Sqlite3.bind(stmt, params)
    rows = collect_rows(db, stmt, [])
    Sqlite3.release(db, stmt)
    rows
  end

  defp collect_rows(db, stmt, acc) do
    case Sqlite3.step(db, stmt) do
      {:row, row} -> collect_rows(db, stmt, [row_to_book(row) | acc])
      :done -> Enum.reverse(acc)
      {:error, reason} -> raise "query failed: #{inspect(reason)}"
    end
  end

  defp row_to_book([id, title, author, year, isbn]) do
    %{id: id, title: title, author: author, year: year, isbn: isbn}
  end
end
