defmodule BooksApi.Books do
  @moduledoc false
  alias BooksApi.Repo

  @fields ["title", "author", "year", "isbn"]

  def list_books(nil) do
    case Repo.query("SELECT id, title, author, year, isbn FROM books ORDER BY id ASC") do
      {:ok, rows} -> {:ok, Enum.map(rows, &row_to_book/1)}
      other -> other
    end
  end

  def list_books(author) when is_binary(author) do
    pattern = "%" <> escape_like(author) <> "%"

    case Repo.query(
           "SELECT id, title, author, year, isbn FROM books WHERE LOWER(author) LIKE LOWER(?) ESCAPE '\\' ORDER BY id ASC",
           [pattern]
         ) do
      {:ok, rows} -> {:ok, Enum.map(rows, &row_to_book/1)}
      other -> other
    end
  end

  def get_book(id) do
    case Repo.query("SELECT id, title, author, year, isbn FROM books WHERE id = ?", [id]) do
      {:ok, [row]} -> {:ok, row_to_book(row)}
      {:ok, []} -> {:error, :not_found}
      other -> other
    end
  end

  def create_book(attrs) when is_map(attrs) do
    case validate_required(attrs) do
      {:ok, clean} ->
        case Repo.insert(
               "INSERT INTO books (title, author, year, isbn) VALUES (?, ?, ?, ?)",
               [clean.title, clean.author, clean.year, clean.isbn]
             ) do
          {:ok, id} -> get_book(id)
          other -> other
        end

      {:error, _} = err ->
        err
    end
  end

  def update_book(id, attrs) when is_map(attrs) do
    case get_book(id) do
      {:error, :not_found} = err ->
        err

      {:ok, existing} ->
        # title/author required on PUT; year/isbn omitted -> keep, explicit nil -> clear
        merged =
          existing
          |> Map.merge(pick(attrs, @fields, :keep))

        case validate_required(merged) do
          {:ok, clean} ->
            case Repo.execute(
                   "UPDATE books SET title = ?, author = ?, year = ?, isbn = ? WHERE id = ?",
                   [clean.title, clean.author, clean.year, clean.isbn, id]
                 ) do
              :ok -> get_book(id)
              other -> other
            end

          {:error, _} = err ->
            err
        end

      other ->
        other
    end
  end

  def delete_book(id) do
    case get_book(id) do
      {:error, :not_found} = err ->
        err

      {:ok, _} ->
        case Repo.execute("DELETE FROM books WHERE id = ?", [id]) do
          :ok -> :ok
          other -> other
        end

      other ->
        other
    end
  end

  # --- validation ---

  defp validate_required(attrs) do
    with {:ok, title} <- required_string(attrs, "title"),
         {:ok, author} <- required_string(attrs, "author"),
         {:ok, year} <- optional_year(attrs),
         {:ok, isbn} <- optional_string(attrs, "isbn") do
      {:ok, %{title: title, author: author, year: year, isbn: isbn}}
    end
  end

  defp required_string(attrs, key) do
    case Map.fetch(attrs, key) do
      {:ok, v} when is_binary(v) ->
        if String.trim(v) == "" do
          {:error, "#{key} is required"}
        else
          {:ok, v}
        end

      {:ok, _} ->
        {:error, "#{key} is required"}

      :error ->
        {:error, "#{key} is required"}
    end
  end

  defp optional_year(attrs) do
    case Map.fetch(attrs, "year") do
      {:ok, nil} -> {:ok, nil}
      {:ok, y} when is_integer(y) -> {:ok, y}
      {:ok, _} -> {:error, "year must be an integer"}
      :error -> {:ok, nil}
    end
  end

  defp optional_string(attrs, key) do
    case Map.fetch(attrs, key) do
      {:ok, nil} -> {:ok, nil}
      {:ok, v} when is_binary(v) -> {:ok, v}
      {:ok, _} -> {:error, "#{key} must be a string"}
      :error -> {:ok, nil}
    end
  end

  # pick only present keys; :keep means present key overrides (including nil)
  defp pick(_map, [], _mode), do: %{}

  defp pick(attrs, [key | rest], _mode) do
    base = pick(attrs, rest, :keep)

    case Map.fetch(attrs, key) do
      {:ok, v} -> Map.put(base, key, v)
      :error -> base
    end
  end

  defp row_to_book(%{"id" => id, "title" => title, "author" => author, "year" => year, "isbn" => isbn}) do
    %{"id" => id, "title" => title, "author" => author, "year" => year, "isbn" => isbn}
  end

  defp escape_like(s) do
    s
    |> String.replace("\\", "\\\\")
    |> String.replace("%", "\\%")
    |> String.replace("_", "\\_")
  end
end
