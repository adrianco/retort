defmodule BookApi.Books.BookRepo do
  @moduledoc """
  Repository module for Book operations.
  """

  import Ecto.Query
  alias BookApi.Repo
  alias BookApi.Books.Book

  @doc """
  Create a new book.
  """
  def create(attrs \\ %{}) do
    %Book{}
    |> Book.changeset(attrs)
    |> Repo.insert()
  end

  @doc """
  List all books, optionally filtered by author.
  """
  def list(author_filter \\ nil)
  def list(nil), do: Repo.all(from b in Book)
  def list(author_filter), do: Book |> where([b], b.author == ^author_filter) |> Repo.all()

  @doc """
  Get a single book by ID.
  """
  def get(id) do
    Repo.get(Book, id)
  end

  @doc """
  Get a single book by ID, returning {:ok, book} or {:error, :not_found}.
  """
  def get!(id) do
    case Repo.get(Book, id) do
      nil -> {:error, :not_found}
      book -> {:ok, book}
    end
  end

  @doc """
  Update a book.
  """
  def update(id, attrs) do
    case Repo.get(Book, id) do
      nil -> {:error, :not_found}
      book ->
        book
        |> Book.changeset(attrs)
        |> Repo.update()
    end
  end

  @doc """
  Delete a book.
  """
  def delete(id) do
    case Repo.get(Book, id) do
      nil -> {:error, :not_found}
      book -> Repo.delete(book)
    end
  end
end
