defmodule BooksApi.Books do
  @moduledoc """
  Validation and CRUD over BooksApi.Repo.

  Errors: {:error, :not_found} | {:error, {:validation, message}} | {:error, :db}
  """

  alias BooksApi.Repo

  @spec create(map()) :: {:ok, map()} | {:error, term()}
  def create(attrs) when is_map(attrs) do
    with {:ok, title} <- required_string(attrs, "title"),
         {:ok, author} <- required_string(attrs, "author"),
         {:ok, year} <- optional_year(attrs),
         {:ok, isbn} <- optional_isbn(attrs) do
      case Repo.insert(title, author, year, isbn) do
        {:ok, id} -> {:ok, %{id: id, title: title, author: author, year: year, isbn: isbn}}
        _ -> {:error, :db}
      end
    end
  end

  def list(author_filter \\ nil)

  def list(nil), do: all_books()
  def list(""), do: all_books()

  def list(author) when is_binary(author) do
    case Repo.by_author(author) do
      {:ok, rows} -> {:ok, Enum.map(rows, &row_to_book/1)}
      _ -> {:error, :db}
    end
  end

  def get(id) when is_integer(id) do
    case Repo.get(id) do
      {:ok, [row | _]} -> {:ok, row_to_book(row)}
      {:ok, []} -> {:error, :not_found}
      _ -> {:error, :db}
    end
  end

  def get(_), do: {:error, :not_found}

  def update(id, attrs) when is_integer(id) and is_map(attrs) do
    case get(id) do
      {:error, :not_found} ->
        {:error, :not_found}

      {:ok, existing} ->
        merged = merge(existing, attrs)

        with {:ok, title} <- required_string(merged, "title"),
             {:ok, author} <- required_string(merged, "author"),
             {:ok, year} <- optional_year(merged),
             {:ok, isbn} <- optional_isbn(merged) do
          case Repo.update(id, title, author, year, isbn) do
            :ok -> {:ok, %{id: id, title: title, author: author, year: year, isbn: isbn}}
            :not_found -> {:error, :not_found}
            _ -> {:error, :db}
          end
        end

      other ->
        other
    end
  end

  def update(_, _), do: {:error, :not_found}

  def delete(id) when is_integer(id) do
    case Repo.delete(id) do
      :ok -> :ok
      :not_found -> {:error, :not_found}
      _ -> {:error, :db}
    end
  end

  def delete(_), do: {:error, :not_found}

  defp all_books do
    case Repo.all() do
      {:ok, rows} -> {:ok, Enum.map(rows, &row_to_book/1)}
      _ -> {:error, :db}
    end
  end

  # Merge: omitted keys keep stored values, explicit nil clears year/isbn
  # (and fails title/author validation, as required).
  defp merge(existing, attrs) do
    base = %{
      "title" => existing.title,
      "author" => existing.author,
      "year" => existing.year,
      "isbn" => existing.isbn
    }

    Enum.reduce(["title", "author", "year", "isbn"], base, fn key, acc ->
      if Map.has_key?(attrs, key), do: Map.put(acc, key, Map.get(attrs, key)), else: acc
    end)
  end

  defp row_to_book([id, title, author, year, isbn]) do
    %{id: id, title: title, author: author, year: year, isbn: isbn}
  end

  defp required_string(attrs, key) do
    case Map.get(attrs, key) do
      value when is_binary(value) ->
        if String.trim(value) == "",
          do: {:error, {:validation, "#{key} is required"}},
          else: {:ok, value}

      nil ->
        {:error, {:validation, "#{key} is required"}}

      _ ->
        {:error, {:validation, "#{key} must be a string"}}
    end
  end

  defp optional_year(attrs) do
    case Map.get(attrs, "year") do
      nil -> {:ok, nil}
      year when is_integer(year) -> {:ok, year}
      _ -> {:error, {:validation, "year must be an integer"}}
    end
  end

  defp optional_isbn(attrs) do
    case Map.get(attrs, "isbn") do
      nil -> {:ok, nil}
      isbn when is_binary(isbn) -> {:ok, isbn}
      _ -> {:error, {:validation, "isbn must be a string"}}
    end
  end
end
