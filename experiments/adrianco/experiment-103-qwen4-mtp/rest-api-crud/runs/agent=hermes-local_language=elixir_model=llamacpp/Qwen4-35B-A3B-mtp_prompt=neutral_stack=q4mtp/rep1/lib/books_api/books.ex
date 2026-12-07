defmodule BooksAPI.Books do
  @moduledoc """
  Book CRUD operations with input validation.

  Every function returns a tagged tuple: `{:ok, value}` on success or
  `{:error, reason}` on failure. Validation and not-found reasons are atoms
  (`:title_required`, `:author_required`, `:invalid_year`, `:invalid_isbn`,
  `:not_found`, ...); database problems are `{:db_error, detail}`.
  """

  alias BooksAPI.Repo

  @select_columns "id, title, author, year, isbn"

  @doc """
  Creates a book from `attrs` (string or atom keys) and returns the stored
  book including its generated `id`.

  `title` and `author` are required (non-blank strings); `year` and `isbn`
  are optional.
  """
  def create_book(attrs) do
    with {:ok, cleaned} <- validate(attrs) do
      result =
        Repo.execute(
          "INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)",
          [cleaned.title, cleaned.author, cleaned.year, cleaned.isbn]
        )

      case result do
        :ok ->
          case Repo.query("SELECT last_insert_rowid()") do
            {:ok, [[id]]} -> get_book(id)
            {:ok, other} -> {:error, {:db_error, {:unexpected_rowid_result, other}}}
            {:error, reason} -> {:error, {:db_error, reason}}
          end

        {:error, reason} ->
          {:error, {:db_error, reason}}
      end
    end
  end

  @doc """
  Lists all books ordered by id.

  ## Options

    * `:author` - when a string is given, only books whose author matches it
      as a case-insensitive substring are returned. SQL LIKE wildcards inside
      the filter value are treated as literals.
  """
  def list_books(opts \\ []) do
    {sql, params} = list_query(Keyword.get(opts, :author))

    case Repo.query(sql, params) do
      {:ok, rows} -> {:ok, Enum.map(rows, &row_to_book/1)}
      {:error, reason} -> {:error, {:db_error, reason}}
    end
  end

  @doc "Fetches a single book by id, or `{:error, :not_found}`."
  def get_book(id) do
    case Repo.query("SELECT #{@select_columns} FROM books WHERE id = ?", [id]) do
      {:ok, [row]} -> {:ok, row_to_book(row)}
      {:ok, []} -> {:error, :not_found}
      {:error, reason} -> {:error, {:db_error, reason}}
    end
  end

  @doc """
  Updates a book. Fields absent from `attrs` keep their current values;
  `nil` values explicitly clear optional fields. The merged result is
  re-validated, so `title` and `author` can never end up blank.
  """
  def update_book(id, attrs) do
    with {:ok, existing} <- get_book(id) do
      merged = Map.merge(book_to_params(existing), attrs)

      case validate(merged) do
        {:ok, cleaned} ->
          result =
            Repo.execute(
              "UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?",
              [cleaned.title, cleaned.author, cleaned.year, cleaned.isbn, id]
            )

          case result do
            :ok -> get_book(id)
            {:error, reason} -> {:error, {:db_error, reason}}
          end

        {:error, reason} ->
          {:error, reason}
      end
    end
  end

  @doc "Deletes a book by id; returns the deleted book or `{:error, :not_found}`."
  def delete_book(id) do
    with {:ok, book} <- get_book(id) do
      case Repo.execute("DELETE FROM books WHERE id = ?", [id]) do
        :ok -> {:ok, book}
        {:error, reason} -> {:error, {:db_error, reason}}
      end
    end
  end

  # --- Validation ---

  @doc false
  def validate(attrs) when is_map(attrs) do
    with {:ok, title} <- required_string(attrs, "title", :title, :title_required),
         {:ok, author} <- required_string(attrs, "author", :author, :author_required),
         {:ok, year} <- parse_year(pick(attrs, "year", :year)),
         {:ok, isbn} <- parse_isbn(pick(attrs, "isbn", :isbn)) do
      {:ok, %{title: title, author: author, year: year, isbn: isbn}}
    end
  end

  def validate(_), do: {:error, :invalid_body}

  defp pick(attrs, string_key, atom_key) do
    case Map.fetch(attrs, string_key) do
      {:ok, value} -> value
      :error -> Map.get(attrs, atom_key)
    end
  end

  defp required_string(attrs, string_key, atom_key, error) do
    case pick(attrs, string_key, atom_key) do
      value when is_binary(value) ->
        trimmed = String.trim(value)

        if trimmed == "" do
          {:error, error}
        else
          {:ok, trimmed}
        end

      _other ->
        {:error, error}
    end
  end

  defp parse_year(nil), do: {:ok, nil}
  defp parse_year(year) when is_integer(year), do: {:ok, year}

  defp parse_year(year) when is_binary(year) do
    case Integer.parse(String.trim(year)) do
      {value, ""} -> {:ok, value}
      _other -> {:error, :invalid_year}
    end
  end

  defp parse_year(_other), do: {:error, :invalid_year}

  defp parse_isbn(nil), do: {:ok, nil}

  defp parse_isbn(isbn) when is_binary(isbn) do
    trimmed = String.trim(isbn)

    if trimmed == "" do
      {:ok, nil}
    else
      {:ok, trimmed}
    end
  end

  defp parse_isbn(isbn) when is_integer(isbn), do: {:ok, Integer.to_string(isbn)}
  defp parse_isbn(_other), do: {:error, :invalid_isbn}

  # --- Queries ---

  defp list_query(nil), do: unfiltered_query()

  defp list_query(author) when is_binary(author) do
    pattern = "%" <> escape_like(String.downcase(author)) <> "%"

    {
      "SELECT #{@select_columns} FROM books WHERE LOWER(author) LIKE ? ESCAPE '\\' ORDER BY id",
      [pattern]
    }
  end

  defp list_query(_other), do: unfiltered_query()

  defp unfiltered_query do
    {"SELECT #{@select_columns} FROM books ORDER BY id", []}
  end

  # Escape SQL LIKE wildcards so user input matches literally.
  # Backslashes must be doubled first, then % and _.
  defp escape_like(string) do
    string
    |> String.replace("\\", "\\\\")
    |> String.replace("%", "\\%")
    |> String.replace("_", "\\_")
  end

  defp row_to_book([id, title, author, year, isbn]) do
    %{id: id, title: title, author: author, year: year, isbn: isbn}
  end

  defp book_to_params(book) do
    %{
      "title" => book.title,
      "author" => book.author,
      "year" => book.year,
      "isbn" => book.isbn
    }
  end
end
