defmodule BookApi.BooksTest do
  @moduledoc """
  Unit tests for the book collection boundary (CRUD + validation),
  exercised directly against the in-memory SQLite repo.
  """

  use BookApi.DataCase

  alias BookApi.Books

  describe "create/1" do
    test "creates a book with all fields" do
      assert {:ok, book} =
               Books.create(%{
                 "title" => "Dune",
                 "author" => "Frank Herbert",
                 "year" => 1965,
                 "isbn" => "978-0441013593"
               })

      assert is_integer(book.id)
      assert book.title == "Dune"
      assert book.author == "Frank Herbert"
      assert book.year == 1965
      assert book.isbn == "978-0441013593"
    end

    test "creates a book with only the required fields" do
      assert {:ok, book} =
               Books.create(%{"title" => "Snow Crash", "author" => "Neal Stephenson"})

      assert book.year == nil
      assert book.isbn == nil
    end

    test "trims surrounding whitespace from title and author" do
      assert {:ok, book} = Books.create(%{"title" => "  Dune  ", "author" => "  Herbert  "})
      assert book.title == "Dune"
      assert book.author == "Herbert"
    end

    test "coerces a numeric-string year to an integer" do
      assert {:ok, book} =
               Books.create(%{"title" => "X", "author" => "Y", "year" => "1999"})

      assert book.year == 1999
    end

    test "accepts atom-keyed params" do
      assert {:ok, book} = Books.create(%{title: "Elixir in Action", author: "Saša Jurić"})
      assert book.title == "Elixir in Action"
    end

    test "rejects a book without a title" do
      assert {:error, :validation, errors} = Books.create(%{"author" => "Herbert"})
      assert errors[:title] == "is required"
    end

    test "rejects a book without an author" do
      assert {:error, :validation, errors} = Books.create(%{"title" => "Dune"})
      assert errors[:author] == "is required"
    end

    test "rejects a blank title" do
      assert {:error, :validation, errors} =
               Books.create(%{"title" => "   ", "author" => "Herbert"})

      assert errors[:title] == "must not be blank"
    end

    test "rejects a non-integer year" do
      assert {:error, :validation, errors} =
               Books.create(%{"title" => "X", "author" => "Y", "year" => "abc"})

      assert errors[:year] == "must be an integer"
    end

    test "does not persist a book that fails validation" do
      assert {:error, :validation, _} = Books.create(%{"author" => "Herbert"})
      assert {:ok, []} = Books.list()
    end
  end

  describe "get/1" do
    test "returns the book with the given id" do
      {:ok, created} = Books.create(%{"title" => "Dune", "author" => "Herbert"})
      assert {:ok, fetched} = Books.get(created.id)
      assert fetched.id == created.id
      assert fetched.title == "Dune"
      assert fetched.author == "Herbert"
    end

    test "returns :not_found for an id that does not exist" do
      assert {:error, :not_found} = Books.get(999_999)
    end
  end

  describe "list/1" do
    test "returns all books ordered by id" do
      {:ok, a} = Books.create(%{"title" => "A", "author" => "Alice"})
      {:ok, b} = Books.create(%{"title" => "B", "author" => "Bob"})

      assert {:ok, books} = Books.list()
      assert Enum.map(books, & &1.id) == [a.id, b.id]
    end

    test "returns an empty list when there are no books" do
      assert {:ok, []} = Books.list()
    end

    test "filters by author as a case-insensitive substring" do
      {:ok, _} = Books.create(%{"title" => "Dune", "author" => "Frank Herbert"})
      {:ok, _} = Books.create(%{"title" => "Speaker for the Dead", "author" => "Orson Scott Card"})
      {:ok, _} = Books.create(%{"title" => "Ender's Game", "author" => "Orson Scott Card"})

      assert {:ok, [dune]} = Books.list(author: "herbert")
      assert dune.title == "Dune"

      assert {:ok, cards} = Books.list(author: "ORSON")
      assert length(cards) == 2
    end

    test "treats a missing or empty author filter as 'no filter'" do
      {:ok, _} = Books.create(%{"title" => "A", "author" => "Alice"})
      {:ok, _} = Books.create(%{"title" => "B", "author" => "Bob"})

      assert {:ok, all} = Books.list()
      assert length(all) == 2

      assert {:ok, all_empty} = Books.list(author: "")
      assert length(all_empty) == 2

      assert {:ok, all_nil} = Books.list(author: nil)
      assert length(all_nil) == 2
    end

    test "author filter with no matches returns an empty list" do
      {:ok, _} = Books.create(%{"title" => "Dune", "author" => "Frank Herbert"})
      assert {:ok, []} = Books.list(author: "Nobody")
    end
  end

  describe "update/2" do
    test "updates the provided fields and preserves the rest" do
      {:ok, book} =
        Books.create(%{
          "title" => "Dune",
          "author" => "Frank Herbert",
          "year" => 1965,
          "isbn" => "978-0441013593"
        })

      assert {:ok, updated} =
               Books.update(book.id, %{"title" => "Dune Messiah", "year" => 1969})

      assert updated.id == book.id
      assert updated.title == "Dune Messiah"
      assert updated.year == 1969
      assert updated.author == "Frank Herbert"
      assert updated.isbn == "978-0441013593"
    end

    test "returns :not_found when updating a missing book" do
      assert {:error, :not_found} = Books.update(999_999, %{"title" => "X"})
    end

    test "rejects an invalid update without changing the book" do
      {:ok, book} = Books.create(%{"title" => "Dune", "author" => "Herbert"})

      assert {:error, :validation, errors} = Books.update(book.id, %{"title" => "   "})
      assert errors[:title] == "must not be blank"

      # unchanged
      assert {:ok, unchanged} = Books.get(book.id)
      assert unchanged.title == "Dune"
    end

    test "an update with no fields is a no-op that returns the book" do
      {:ok, book} = Books.create(%{"title" => "Dune", "author" => "Herbert"})
      assert {:ok, updated} = Books.update(book.id, %{})
      assert updated.id == book.id
      assert updated.title == "Dune"
    end
  end

  describe "delete/1" do
    test "deletes an existing book" do
      {:ok, book} = Books.create(%{"title" => "Dune", "author" => "Herbert"})

      assert :ok = Books.delete(book.id)
      assert {:error, :not_found} = Books.get(book.id)
    end

    test "returns :not_found when deleting a missing book" do
      assert {:error, :not_found} = Books.delete(999_999)
    end
  end
end