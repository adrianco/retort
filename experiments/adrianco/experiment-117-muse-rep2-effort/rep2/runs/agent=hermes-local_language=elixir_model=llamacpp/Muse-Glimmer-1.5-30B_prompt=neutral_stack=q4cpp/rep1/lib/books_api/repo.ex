defmodule BooksApi.Repo do
  @moduledoc """
  Single-connection SQLite (Exqlite) GenServer. Serializing all SQL
  through one process avoids concurrent-connection issues and makes
  insert + last_insert_rowid atomic.
  """
  use GenServer

  alias Exqlite.Sqlite3

  @schema """
  CREATE TABLE IF NOT EXISTS books (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    title TEXT NOT NULL,
    author TEXT NOT NULL,
    year INTEGER,
    isbn TEXT
  )
  """

  def start_link(db_path) do
    GenServer.start_link(__MODULE__, db_path, name: __MODULE__)
  end

  @doc "Drop and recreate the books table (test isolation)."
  def reset, do: GenServer.call(__MODULE__, :reset)

  def all, do: GenServer.call(__MODULE__, :all)

  def by_author(filter) when is_binary(filter) do
    GenServer.call(__MODULE__, {:by_author, filter})
  end

  def get(id) when is_integer(id), do: GenServer.call(__MODULE__, {:get, id})

  def insert(title, author, year, isbn) do
    GenServer.call(__MODULE__, {:insert, title, author, year, isbn})
  end

  def update(id, title, author, year, isbn) do
    GenServer.call(__MODULE__, {:update, id, title, author, year, isbn})
  end

  def delete(id) when is_integer(id), do: GenServer.call(__MODULE__, {:delete, id})

  @impl true
  def init(db_path) do
    case Sqlite3.open(db_path) do
      {:ok, conn} ->
        case Sqlite3.execute(conn, @schema) do
          :ok -> {:ok, conn}
          {:error, reason} -> {:stop, reason}
        end

      other ->
        {:stop, other}
    end
  end

  @impl true
  def handle_call(:reset, _from, conn) do
    result =
      case Sqlite3.execute(conn, "DROP TABLE IF EXISTS books") do
        :ok -> Sqlite3.execute(conn, @schema)
        other -> other
      end

    {:reply, result, conn}
  end

  def handle_call(:all, _from, conn) do
    {:reply, query(conn, "SELECT id, title, author, year, isbn FROM books ORDER BY id", []), conn}
  end

  def handle_call({:by_author, filter}, _from, conn) do
    pattern = "%" <> escape_like(filter) <> "%"

    {:reply,
     query(
       conn,
       "SELECT id, title, author, year, isbn FROM books WHERE LOWER(author) LIKE LOWER(?) ESCAPE '\\' ORDER BY id",
       [pattern]
     ), conn}
  end

  def handle_call({:get, id}, _from, conn) do
    {:reply, query(conn, "SELECT id, title, author, year, isbn FROM books WHERE id = ?", [id]),
     conn}
  end

  def handle_call({:insert, title, author, year, isbn}, _from, conn) do
    result =
      with {:ok, stmt} <-
             Sqlite3.prepare(
               conn,
               "INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)"
             ),
           :ok <- bind_safe(stmt, [title, author, year, isbn]),
           :done <- Sqlite3.step(conn, stmt),
           {:ok, id} <- Sqlite3.last_insert_rowid(conn) do
        {:ok, id}
      else
        {:error, _} = error -> error
        other -> {:error, other}
      end

    {:reply, result, conn}
  end

  def handle_call({:update, id, title, author, year, isbn}, _from, conn) do
    result =
      with {:ok, stmt} <-
             Sqlite3.prepare(
               conn,
               "UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?"
             ),
           :ok <- bind_safe(stmt, [title, author, year, isbn, id]),
           :done <- Sqlite3.step(conn, stmt),
           {:ok, changes} <- Sqlite3.changes(conn) do
        if changes > 0, do: :ok, else: :not_found
      else
        {:error, _} = error -> error
        other -> {:error, other}
      end

    {:reply, result, conn}
  end

  def handle_call({:delete, id}, _from, conn) do
    result =
      with {:ok, stmt} <- Sqlite3.prepare(conn, "DELETE FROM books WHERE id = ?"),
           :ok <- bind_safe(stmt, [id]),
           :done <- Sqlite3.step(conn, stmt),
           {:ok, changes} <- Sqlite3.changes(conn) do
        if changes > 0, do: :ok, else: :not_found
      else
        {:error, _} = error -> error
        other -> {:error, other}
      end

    {:reply, result, conn}
  end

  defp bind_safe(stmt, params) do
    Sqlite3.bind(stmt, params)
  rescue
    ArgumentError -> {:error, :invalid_params}
  end

  defp escape_like(value) do
    value
    |> String.replace("\\", "\\\\")
    |> String.replace("%", "\\%")
    |> String.replace("_", "\\_")
  end

  # Returns {:ok, [row_list]} or {:error, reason}
  defp query(conn, sql, params) do
    with {:ok, stmt} <- Sqlite3.prepare(conn, sql),
         :ok <- bind_safe(stmt, params) do
      collect_rows(conn, stmt, [])
    else
      {:error, _} = error -> error
      other -> {:error, other}
    end
  end

  defp collect_rows(conn, stmt, acc) do
    case Sqlite3.step(conn, stmt) do
      {:row, row} -> collect_rows(conn, stmt, [row | acc])
      :done -> {:ok, Enum.reverse(acc)}
      {:error, _} = error -> error
    end
  end
end
