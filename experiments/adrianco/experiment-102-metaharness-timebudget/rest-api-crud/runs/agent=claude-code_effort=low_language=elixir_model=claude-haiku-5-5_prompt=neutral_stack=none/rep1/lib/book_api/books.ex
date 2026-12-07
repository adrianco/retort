defmodule BookApi.Books do
  @moduledoc "Context for managing the book collection."
  import Ecto.Query

  alias BookApi.Repo
  alias BookApi.Books.Book

  @spec create_book(map()) :: {:ok, Book.t()} | {:error, Ecto.Changeset.t()}
  def create_book(attrs) do
    %Book{}
    |> Book.changeset(attrs)
    |> Repo.insert()
  end

  @doc "Lists books ordered by id. Supports an optional case-insensitive `:author` filter."
  @spec list_books(keyword()) :: [Book.t()]
  def list_books(opts \\ []) do
    author = Keyword.get(opts, :author)

    Book
    |> maybe_filter_author(author)
    |> order_by([b], asc: b.id)
    |> Repo.all()
  end

  @spec get_book(term()) :: {:ok, Book.t()} | {:error, :not_found}
  def get_book(id) do
    with int when is_integer(int) <- parse_id(id),
         %Book{} = book <- Repo.get(Book, int) do
      {:ok, book}
    else
      _ -> {:error, :not_found}
    end
  end

  @spec update_book(term(), map()) ::
          {:ok, Book.t()} | {:error, :not_found} | {:error, Ecto.Changeset.t()}
  def update_book(id, attrs) do
    with {:ok, book} <- get_book(id) do
      book
      |> Book.changeset(attrs)
      |> Repo.update()
    end
  end

  @spec delete_book(term()) :: {:ok, Book.t()} | {:error, :not_found}
  def delete_book(id) do
    with {:ok, book} <- get_book(id) do
      Repo.delete(book)
    end
  end

  defp maybe_filter_author(query, author) when is_binary(author) and author != "" do
    where(query, [b], fragment("lower(?) = lower(?)", b.author, ^author))
  end

  defp maybe_filter_author(query, _), do: query

  defp parse_id(id) when is_integer(id), do: id

  defp parse_id(id) when is_binary(id) do
    case Integer.parse(id) do
      {int, ""} when int > 0 -> int
      _ -> nil
    end
  end

  defp parse_id(_), do: nil
end
