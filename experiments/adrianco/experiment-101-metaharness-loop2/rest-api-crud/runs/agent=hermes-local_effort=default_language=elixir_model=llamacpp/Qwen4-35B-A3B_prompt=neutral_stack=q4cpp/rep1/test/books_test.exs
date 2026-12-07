defmodule BooksAPI.BooksTest do
  @moduledoc """
  Unit tests for the book collection context: validation rules and CRUD
  behaviour on top of the SQLite repo.
  """

  use ExUnit.Case, async: false

  alias BooksAPI.Books
  alias BooksAPI.Repo

  setup do
    :ok = Repo.reset()
    :ok
  end

  defp valid_params(overrides \\ %{}) do
    Map.merge(
      %{
        "title" => "The Hobbit",
        "author" => "J.R.R. Tolkien",
        "year" => 1937,
        "isbn" => "978-0261103283"
      },
      overrides
    )
  end

  describe "create_book/1" do
    test "creates a book with all fields" do
      assert {:ok, book} = Books.create_book(valid_params())

      assert book.id > 0
      assert book.title == "The Hobbit"
      assert book.author == "J.R.R. Tolkien"
      assert book.year == 1937
      assert book.isbn == "978-0261103283"
    end

    test "creates a book with only the required fields" do
      assert {:ok, book} = Books.create_book(%{"title" => "Dune", "author" => "Frank Herbert"})

      assert book.year == nil
      assert book.isbn == nil
    end

    test "trims surrounding whitespace from strings" do
      assert {:ok, book} =
               Books.create_book(%{"title" => "  Dune  ", "author" => " Frank Herbert "})

      assert book.title == "Dune"
      assert book.author == "Frank Herbert"
    end

    test "rejects a missing title" do
      assert {:error, :invalid, message} = Books.create_book(%{"author" => "Someone"})
      assert message =~ "title"
    end

    test "rejects a missing author" do
      assert {:error, :invalid, message} = Books.create_book(%{"title" => "Something"})
      assert message =~ "author"
    end

    test "rejects blank titles and authors" do
      assert {:error, :invalid, _message} =
               Books.create_book(%{"title" => "   ", "author" => "X"})

      assert {:error, :invalid, _message} =
               Books.create_book(%{"title" => "X", "author" => ""})
    end

    test "rejects non-string titles and authors" do
      assert {:error, :invalid, _message} =
               Books.create_book(%{"title" => 42, "author" => "X"})

      assert {:error, :invalid, _message} =
               Books.create_book(%{"title" => "X", "author" => nil})
    end

    test "coerces a numeric-string year" do
      assert {:ok, book} = Books.create_book(valid_params(%{"year" => "1937"}))
      assert book.year == 1937
    end

    test "rejects a garbage year" do
      assert {:error, :invalid, message} =
               Books.create_book(valid_params(%{"year" => "soon"}))

      assert message =~ "year"
    end

    test "rejects a non-string isbn" do
      assert {:error, :invalid, message} = Books.create_book(valid_params(%{"isbn" => 123}))
      assert message =~ "isbn"
    end

    test "ignores unknown fields" do
      assert {:ok, book} = Books.create_book(valid_params(%{"publisher" => "Allen & Unwin"}))
      refute Map.has_key?(book, :publisher)
    end
  end

  describe "list_books/1" do
    setup do
      {:ok, _} = Books.create_book(%{"title" => "A", "author" => "Alice"})
      {:ok, _} = Books.create_book(%{"title" => "B", "author" => "Bob"})
      {:ok, _} = Books.create_book(%{"title" => "C", "author" => "alice"})
      :ok
    end

    test "lists every book when unfiltered" do
      assert {:ok, books} = Books.list_books()
      assert length(books) == 3
      assert Enum.map(books, & &1.title) == ["A", "B", "C"]
    end

    test "filters by author, case-insensitively" do
      assert {:ok, books} = Books.list_books("alice")
      assert Enum.map(books, & &1.title) == ["A", "C"]

      assert {:ok, books} = Books.list_books("ALICE")
      assert length(books) == 2
    end

    test "matches authors by case-insensitive substring" do
      {:ok, _} = Books.create_book(%{"title" => "D", "author" => "J.R.R. Tolkien"})

      assert {:ok, books} = Books.list_books("tolkien")
      assert Enum.map(books, & &1.title) == ["D"]
    end

    test "treats LIKE wildcards in the filter literally" do
      {:ok, _} = Books.create_book(%{"title" => "D", "author" => "J.R.R. Tolkien"})

      assert {:ok, []} = Books.list_books("%")
      assert {:ok, []} = Books.list_books("tol%kien")
    end

    test "a blank filter lists everything" do
      assert {:ok, books} = Books.list_books("")
      assert length(books) == 3
    end

    test "returns an empty list for an unknown author" do
      assert {:ok, []} = Books.list_books("nobody")
    end
  end

  describe "get_book/1" do
    test "fetches an existing book" do
      {:ok, created} = Books.create_book(valid_params())

      assert {:ok, book} = Books.get_book(created.id)
      assert book.title == "The Hobbit"
    end

    test "returns not_found for a missing book" do
      assert {:error, :not_found} = Books.get_book(999_999)
    end
  end

  describe "update_book/2" do
    test "updates only the provided fields" do
      {:ok, created} = Books.create_book(valid_params())

      assert {:ok, book} = Books.update_book(created.id, %{"year" => 1966})

      assert book.title == "The Hobbit"
      assert book.author == "J.R.R. Tolkien"
      assert book.year == 1966
    end

    test "clears an optional field with an explicit null" do
      {:ok, created} = Books.create_book(valid_params())

      assert {:ok, book} = Books.update_book(created.id, %{"isbn" => nil})
      assert book.isbn == nil
      assert book.year == 1937
    end

    test "rejects an update that would blank the title" do
      {:ok, created} = Books.create_book(valid_params())

      assert {:error, :invalid, message} = Books.update_book(created.id, %{"title" => ""})
      assert message =~ "title"
    end

    test "returns not_found for a missing book" do
      assert {:error, :not_found} = Books.update_book(999_999, %{"year" => 2000})
    end
  end

  describe "delete_book/1" do
    test "deletes an existing book and reports not_found afterwards" do
      {:ok, created} = Books.create_book(valid_params())

      assert {:ok, deleted} = Books.delete_book(created.id)
      assert deleted.id == created.id

      assert {:error, :not_found} = Books.get_book(created.id)
    end

    test "returns not_found for a missing book" do
      assert {:error, :not_found} = Books.delete_book(999_999)
    end
  end
end
