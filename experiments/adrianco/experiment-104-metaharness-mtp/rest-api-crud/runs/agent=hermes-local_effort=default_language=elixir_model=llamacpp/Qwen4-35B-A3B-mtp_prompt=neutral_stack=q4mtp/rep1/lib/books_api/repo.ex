defmodule BooksAPI.Repo do
  @moduledoc """
  SQLite persistence layer.

  A single `Exqlite.Sqlite3` connection is owned by one GenServer, so all
  SQL is serialized through it. This keeps NIF access safe and avoids
  concurrent-writer contention on the embedded database.
  """

  use GenServer

  alias Exqlite.Sqlite3, as: Sqlite

  @book_columns "id, title, author, year, isbn"
  @select_book "SELECT #{@book_columns} FROM books"

  # --- Public API ---

  def start_link(opts) do
    GenServer.start_link(__MODULE__, opts, name: __MODULE__)
  end

  @doc "Remove all books. Intended for test isolation."
  def reset, do: call(:reset)

  @doc "Return all books ordered by id."
  def list_books, do: call(:list_books)

  @doc "Return books whose author contains `filter` (case-insensitive substring)."
  def search_books_by_author(filter), do: call({:search_by_author, filter})

  @doc "Fetch a single book. Returns `{:ok, book}` or `:error`."
  def get_book(id), do: call({:get, id})

  @doc "Insert a new book. Returns `{:ok, book}` (with id) or `{:error, reason}`."
  def insert_book(attrs), do: call({:insert, attrs})

  @doc "Update a book. Returns `{:ok, book}`, `:not_found`, or `{:error, reason}`."
  def update_book(id, attrs), do: call({:update, id, attrs})

  @doc "Delete a book. Returns `:ok` or `:not_found`."
  def delete_book(id), do: call({:delete, id})

  defp call(request), do: GenServer.call(__MODULE__, request)

  # --- GenServer callbacks ---

  @impl true
  def init(opts) do
    path = Keyword.fetch!(opts, :db)
    File.mkdir_p!(Path.dirname(path))

    case Sqlite.open(path) do
      {:ok, db} ->
        :ok =
          Sqlite.execute(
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

        {:ok, %{db: db}}

      {:error, reason} ->
        {:stop, {:failed_to_open_database, reason}}
    end
  end

  @impl true
  def handle_call(:reset, _from, state) do
    {:reply, safe(fn -> :ok = Sqlite.execute(state.db, "DELETE FROM books") end), state}
  end

  def handle_call(:list_books, _from, state) do
    {:reply, safe(fn -> fetch_all(state.db, @select_book <> " ORDER BY id", []) end), state}
  end

  def handle_call({:search_by_author, filter}, _from, state) do
    {:reply,
     safe(fn ->
       sql = @select_book <> " WHERE LOWER(author) LIKE ? ESCAPE '\\' ORDER BY id"
       fetch_all(state.db, sql, [like_pattern(filter)])
     end), state}
  end

  def handle_call({:get, id}, _from, state) do
    {:reply, safe(fn -> fetch_book(state.db, id) end), state}
  end

  def handle_call({:insert, attrs}, _from, state) do
    {:reply,
     safe(fn ->
       sql = "INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)"
       {:ok, stmt} = Sqlite.prepare(state.db, sql)
       :ok = Sqlite.bind(stmt, [attrs.title, attrs.author, attrs.year, attrs.isbn])
       run_stmt(state.db, stmt)
       {:ok, id} = Sqlite.last_insert_rowid(state.db)

       case fetch_book(state.db, id) do
         {:ok, book} -> {:ok, book}
         :error -> {:error, "failed to load the inserted book"}
       end
     end), state}
  end

  def handle_call({:update, id, attrs}, _from, state) do
    {:reply,
     safe(fn ->
       sql = "UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?"
       {:ok, stmt} = Sqlite.prepare(state.db, sql)
       :ok = Sqlite.bind(stmt, [attrs.title, attrs.author, attrs.year, attrs.isbn, id])
       run_stmt(state.db, stmt)

       case fetch_book(state.db, id) do
         {:ok, book} -> {:ok, book}
         :error -> :not_found
       end
     end), state}
  end

  def handle_call({:delete, id}, _from, state) do
    {:reply,
     safe(fn ->
       case fetch_book(state.db, id) do
         :error ->
           :not_found

         {:ok, _book} ->
           sql = "DELETE FROM books WHERE id = ?"
           {:ok, stmt} = Sqlite.prepare(state.db, sql)
           :ok = Sqlite.bind(stmt, [id])
           run_stmt(state.db, stmt)
           :ok
       end
     end), state}
  end

  # --- Helpers ---

  # Step a statement to completion, raising on SQL errors so `safe/1`
  # can convert them into tagged errors.
  defp run_stmt(db, stmt) do
    case Sqlite.step(db, stmt) do
      :done -> :ok
      {:error, reason} -> raise "sqlite error: #{inspect(reason)}"
      other -> raise "unexpected statement result: #{inspect(other)}"
    end
  end

  defp fetch_book(db, id) do
    sql = @select_book <> " WHERE id = ?"
    {:ok, stmt} = Sqlite.prepare(db, sql)
    :ok = Sqlite.bind(stmt, [id])

    case Sqlite.step(db, stmt) do
      {:row, [id, title, author, year, isbn]} ->
        {:ok, book_row(id, title, author, year, isbn)}

      :done ->
        :error

      {:error, reason} ->
        raise "sqlite error: #{inspect(reason)}"

      other ->
        raise "unexpected step result: #{inspect(other)}"
    end
  end

  defp fetch_all(db, sql, params) do
    {:ok, stmt} = Sqlite.prepare(db, sql)
    :ok = Sqlite.bind(stmt, params)
    collect_rows(db, stmt, [])
  end

  defp collect_rows(db, stmt, acc) do
    case Sqlite.step(db, stmt) do
      {:row, [id, title, author, year, isbn]} ->
        collect_rows(db, stmt, [book_row(id, title, author, year, isbn) | acc])

      :done ->
        Enum.reverse(acc)

      {:error, reason} ->
        raise "sqlite error: #{inspect(reason)}"

      other ->
        raise "unexpected step result: #{inspect(other)}"
    end
  end

  defp book_row(id, title, author, year, isbn) do
    %{id: id, title: title, author: author, year: year, isbn: isbn}
  end

  # Build a case-insensitive LIKE pattern, escaping LIKE metacharacters so
  # user input matches literally.
  defp like_pattern(filter) do
    filter
    |> String.downcase()
    |> String.replace("\\", "\\\\")
    |> String.replace("%", "\\%")
    |> String.replace("_", "\\_")
    |> then(fn s -> "%" <> s <> "%" end)
  end

  # Catch NIF/SQL exceptions and turn them into tagged errors instead of
  # crashing the GenServer.
  defp safe(fun) do
    try do
      fun.()
    rescue
      e -> {:error, Exception.message(e)}
    end
  end
end