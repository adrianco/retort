defmodule BookApi.Store do
  @moduledoc """
  SQLite-backed storage for books. A GenServer owns the single database
  connection, which serializes all reads and writes.
  """
  use GenServer

  alias Exqlite.Sqlite3

  @select "SELECT id, title, author, year, isbn FROM books"

  def start_link(opts) do
    GenServer.start_link(__MODULE__, opts, name: Keyword.get(opts, :name, __MODULE__))
  end

  @doc "Inserts a validated book map. Returns `{:ok, book_with_id}`."
  def create(book, server \\ __MODULE__), do: GenServer.call(server, {:create, book})

  @doc "Lists books, optionally filtered by `author:` (exact match)."
  def list(filters \\ [], server \\ __MODULE__), do: GenServer.call(server, {:list, filters})

  @doc "Fetches a book by id. Returns `{:ok, book}` or `{:error, :not_found}`."
  def get(id, server \\ __MODULE__), do: GenServer.call(server, {:get, id})

  @doc """
  Updates the book with `id`. `fun` receives the stored book and returns
  `{:ok, new_book}` or `{:error, reason}`; it runs inside the store process so
  the read-modify-write is atomic.
  """
  def update(id, fun, server \\ __MODULE__), do: GenServer.call(server, {:update, id, fun})

  @doc "Deletes a book. Returns `:ok` or `{:error, :not_found}`."
  def delete(id, server \\ __MODULE__), do: GenServer.call(server, {:delete, id})

  @doc "Removes all books (intended for tests)."
  def clear(server \\ __MODULE__), do: GenServer.call(server, :clear)

  @doc "Checks that the database is reachable."
  def ping(server \\ __MODULE__), do: GenServer.call(server, :ping)

  # Callbacks

  @impl true
  def init(opts) do
    database = Keyword.get(opts, :database, "books.db")
    {:ok, conn} = Sqlite3.open(database)

    :ok =
      Sqlite3.execute(conn, """
      CREATE TABLE IF NOT EXISTS books (
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        title TEXT NOT NULL,
        author TEXT NOT NULL,
        year INTEGER,
        isbn TEXT
      )
      """)

    {:ok, %{conn: conn}}
  end

  @impl true
  def terminate(_reason, %{conn: conn}), do: Sqlite3.close(conn)

  @impl true
  def handle_call({:create, book}, _from, %{conn: conn} = state) do
    :ok =
      run(
        conn,
        "INSERT INTO books (title, author, year, isbn) VALUES (?1, ?2, ?3, ?4)",
        params(book)
      )

    {:ok, id} = Sqlite3.last_insert_rowid(conn)
    {:reply, {:ok, Map.put(book, :id, id)}, state}
  end

  def handle_call({:list, filters}, _from, %{conn: conn} = state) do
    {sql, args} =
      case Keyword.fetch(filters, :author) do
        {:ok, author} -> {@select <> " WHERE author = ?1 ORDER BY id", [author]}
        :error -> {@select <> " ORDER BY id", []}
      end

    {:reply, {:ok, query(conn, sql, args)}, state}
  end

  def handle_call({:get, id}, _from, %{conn: conn} = state) do
    {:reply, fetch_one(conn, id), state}
  end

  def handle_call({:update, id, fun}, _from, %{conn: conn} = state) do
    reply =
      case fetch_one(conn, id) do
        {:error, :not_found} ->
          {:error, :not_found}

        {:ok, existing} ->
          case fun.(existing) do
            {:ok, book} ->
              :ok =
                run(
                  conn,
                  "UPDATE books SET title = ?1, author = ?2, year = ?3, isbn = ?4 WHERE id = ?5",
                  params(book) ++ [id]
                )

              {:ok, Map.put(book, :id, id)}

            {:error, reason} ->
              {:error, reason}
          end
      end

    {:reply, reply, state}
  end

  def handle_call({:delete, id}, _from, %{conn: conn} = state) do
    reply =
      case fetch_one(conn, id) do
        {:error, :not_found} ->
          {:error, :not_found}

        {:ok, _} ->
          :ok = run(conn, "DELETE FROM books WHERE id = ?1", [id])
          :ok
      end

    {:reply, reply, state}
  end

  def handle_call(:clear, _from, %{conn: conn} = state) do
    :ok = run(conn, "DELETE FROM books", [])
    {:reply, :ok, state}
  end

  def handle_call(:ping, _from, %{conn: conn} = state) do
    {:reply, if(query_raw(conn, "SELECT 1", []) == [[1]], do: :ok, else: :error), state}
  end

  # Helpers

  defp params(book), do: [book.title, book.author, book.year, book.isbn]

  defp fetch_one(conn, id) do
    case query(conn, @select <> " WHERE id = ?1", [id]) do
      [] -> {:error, :not_found}
      [row] -> {:ok, row}
    end
  end

  defp run(conn, sql, args) do
    {:ok, stmt} = Sqlite3.prepare(conn, sql)
    :ok = Sqlite3.bind(stmt, args)
    :done = Sqlite3.step(conn, stmt)
    :ok = Sqlite3.release(conn, stmt)
  end

  defp query(conn, sql, args) do
    conn |> query_raw(sql, args) |> Enum.map(&row_to_book/1)
  end

  defp query_raw(conn, sql, args) do
    {:ok, stmt} = Sqlite3.prepare(conn, sql)
    :ok = Sqlite3.bind(stmt, args)
    {:ok, rows} = Sqlite3.fetch_all(conn, stmt, 10_000)
    :ok = Sqlite3.release(conn, stmt)
    rows
  end

  defp row_to_book([id, title, author, year, isbn]) do
    %{id: id, title: title, author: author, year: year, isbn: isbn}
  end
end
