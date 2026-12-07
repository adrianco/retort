defmodule BookApi.BooksTest do
  use ExUnit.Case, async: false

  alias BookApi.{Books, Repo}
  alias BookApi.Books.Book

  setup do
    Repo.delete_all(Book)
    :ok
  end

  @valid %{
    "title" => "Dune",
    "author" => "Frank Herbert",
    "year" => 1965,
    "isbn" => "978-0441013593"
  }

  test "creates a book with normalized ISBN" do
    assert {:ok, book} = Books.create_book(@valid)
    assert book.title == "Dune"
    assert book.isbn == "9780441013593"
  end

  test "requires title and author" do
    assert {:error, cs} = Books.create_book(%{"year" => 2000})
    assert %{title: ["can't be blank"], author: ["can't be blank"]} = errors(cs)
  end

  test "rejects whitespace-only title" do
    assert {:error, cs} = Books.create_book(%{"title" => "   ", "author" => "A"})
    assert Map.has_key?(errors(cs), :title)
  end

  test "rejects invalid ISBN and out-of-range year" do
    assert {:error, cs} = Books.create_book(%{@valid | "isbn" => "123"})
    assert Map.has_key?(errors(cs), :isbn)

    assert {:error, cs} = Books.create_book(%{@valid | "year" => -5})
    assert Map.has_key?(errors(cs), :year)
  end

  test "enforces unique ISBN" do
    assert {:ok, _} = Books.create_book(@valid)
    assert {:error, cs} = Books.create_book(@valid)
    assert Map.has_key?(errors(cs), :isbn)
  end

  test "lists books filtered by author case-insensitively" do
    {:ok, _} = Books.create_book(@valid)
    {:ok, _} = Books.create_book(%{"title" => "Emma", "author" => "Jane Austen"})

    assert [%Book{title: "Dune"}] = Books.list_books(author: "frank herbert")
    assert length(Books.list_books()) == 2
  end

  test "updates and deletes existing books, returns :not_found otherwise" do
    {:ok, book} = Books.create_book(@valid)

    assert {:ok, updated} = Books.update_book(book.id, %{"year" => 1966})
    assert updated.year == 1966
    assert {:ok, _} = Books.delete_book(to_string(book.id))
    assert {:error, :not_found} = Books.get_book(book.id)
    assert {:error, :not_found} = Books.delete_book(book.id)
    assert {:error, :not_found} = Books.get_book("abc")
  end

  defp errors(cs), do: Ecto.Changeset.traverse_errors(cs, fn {m, _} -> m end)
end
