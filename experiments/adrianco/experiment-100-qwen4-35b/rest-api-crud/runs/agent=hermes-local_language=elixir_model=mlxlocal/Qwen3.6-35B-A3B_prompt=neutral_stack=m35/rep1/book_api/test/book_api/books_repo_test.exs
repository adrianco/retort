defmodule BookApi.BooksRepoTest do
  use ExUnit.Case
  doctest BookApi.Books.BookRepo

  setup do
    # Ensure repo is started for tests
    Ecto.Adapters.SQLite3.storage_up(BookApi.Repo.config())

    # Run migrations
    Ecto.Migrator.run(BookApi.Repo, migrations_path(), :up, all: true)

    # Clean up books by deleting all records
    Ecto.Adapters.SQL.query!(BookApi.Repo, "DELETE FROM books", [])

    :ok
  end

  describe "create/1" do
    test "creates a book with valid attributes" do
      attrs = %{title: "The Great Gatsby", author: "F. Scott Fitzgerald", year: 1925, isbn: "978-0743273565"}

      assert {:ok, book} = BookApi.Books.BookRepo.create(attrs)
      assert book.title == "The Great Gatsby"
      assert book.author == "F. Scott Fitzgerald"
      assert book.year == 1925
      assert book.isbn == "978-0743273565"
    end

    test "returns error when title is missing" do
      attrs = %{author: "Unknown", year: 2000}
      assert {:error, changeset} = BookApi.Books.BookRepo.create(attrs)
      assert changeset.errors[:title]
    end

    test "returns error when author is missing" do
      attrs = %{title: "Some Book", year: 2000}
      assert {:error, changeset} = BookApi.Books.BookRepo.create(attrs)
      assert changeset.errors[:author]
    end
  end

  describe "list/1" do
    test "returns all books when no filter" do
      BookApi.Books.BookRepo.create(%{title: "Book One", author: "Author A"})
      BookApi.Books.BookRepo.create(%{title: "Book Two", author: "Author B"})

      books = BookApi.Books.BookRepo.list()
      assert length(books) == 2
    end

    test "filters books by author" do
      BookApi.Books.BookRepo.create(%{title: "Book One", author: "Author A"})
      BookApi.Books.BookRepo.create(%{title: "Book Two", author: "Author A"})
      BookApi.Books.BookRepo.create(%{title: "Book Three", author: "Author B"})

      books = BookApi.Books.BookRepo.list("Author A")
      assert length(books) == 2
      for book <- books, do: assert(book.author == "Author A")
    end
  end

  describe "get!/1" do
    test "returns {:ok, book} for existing book" do
      {:ok, book} = BookApi.Books.BookRepo.create(%{title: "Test Book", author: "Test Author"})
      assert {:ok, ^book} = BookApi.Books.BookRepo.get!(book.id)
    end

    test "returns {:error, :not_found} for non-existing book" do
      assert {:error, :not_found} = BookApi.Books.BookRepo.get!(999)
    end
  end

  describe "update/2" do
    test "updates a book" do
      {:ok, book} = BookApi.Books.BookRepo.create(%{title: "Old Title", author: "Old Author"})

      assert {:ok, updated} = BookApi.Books.BookRepo.update(book.id, %{title: "New Title"})
      assert updated.title == "New Title"
      assert updated.author == "Old Author"
    end

    test "returns error for non-existing book" do
      assert {:error, :not_found} = BookApi.Books.BookRepo.update(999, %{title: "New"})
    end
  end

  describe "delete/1" do
    test "deletes a book" do
      {:ok, book} = BookApi.Books.BookRepo.create(%{title: "To Delete", author: "Author"})
      assert {:ok, deleted_book} = BookApi.Books.BookRepo.delete(book.id)
      assert deleted_book.id == book.id
      assert BookApi.Books.BookRepo.get(book.id) == nil
    end

    test "returns error for non-existing book" do
      assert {:error, :not_found} = BookApi.Books.BookRepo.delete(999)
    end
  end

  defp migrations_path do
    Path.join([__DIR__, "../../priv/repo/migrations"])
  end
end
