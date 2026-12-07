defmodule BooksAPI.BooksTest do
  @moduledoc """
  Unit tests for the CRUD/validation layer against a real (temporary) SQLite
  database.
  """

  use ExUnit.Case, async: false

  alias BooksAPI.Books
  alias BooksAPI.Repo
  alias BooksAPI.TestHelpers

  setup do
    db_path = TestHelpers.unique_db_path()
    start_supervised!({Repo, db_path: db_path})
    on_exit(fn -> File.rm(db_path) end)
    :ok
  end

  defp valid_attrs(overrides \\ %{}) do
    Map.merge(
      %{
        "title" => "The Little Elixir Book",
        "author" => "Jane Doe",
        "year" => 2024,
        "isbn" => "978-3-16-148410-0"
      },
      overrides
    )
  end

  describe "create_book/1" do
    test "creates a book with all fields and returns it with an id" do
      assert {:ok, book} = Books.create_book(valid_attrs())

      assert book.id > 0
      assert book.title == "The Little Elixir Book"
      assert book.author == "Jane Doe"
      assert book.year == 2024
      assert book.isbn == "978-3-16-148410-0"
    end

    test "creates a book with only the required fields" do
      assert {:ok, book} = Books.create_book(%{"title" => "Sparse", "author" => "Nobody"})

      assert book.year == nil
      assert book.isbn == nil
    end

    test "coerces a numeric-string year to an integer" do
      assert {:ok, book} = Books.create_book(valid_attrs(%{"year" => "1999"}))
      assert book.year == 1999
    end

    test "trims surrounding whitespace from title and author" do
      assert {:ok, book} =
               Books.create_book(valid_attrs(%{"title" => "  Padded  ", "author" => "\tJane\n"}))

      assert book.title == "Padded"
      assert book.author == "Jane"
    end

    test "rejects a missing title" do
      assert Books.create_book(%{"author" => "Jane Doe"}) == {:error, :title_required}
    end

    test "rejects a blank title" do
      assert Books.create_book(valid_attrs(%{"title" => "   "})) == {:error, :title_required}
    end

    test "rejects a missing author" do
      assert Books.create_book(%{"title" => "Some Book"}) == {:error, :author_required}
    end

    test "rejects a blank author" do
      assert Books.create_book(valid_attrs(%{"author" => ""})) == {:error, :author_required}
    end

    test "rejects a non-integer year" do
      assert Books.create_book(valid_attrs(%{"year" => "not-a-year"})) == {:error, :invalid_year}
    end

    test "rejects a non-map payload" do
      assert Books.create_book("nope") == {:error, :invalid_body}
    end

    test "nothing is persisted when validation fails" do
      _ = Books.create_book(%{"author" => "Jane Doe"})
      assert {:ok, []} = Books.list_books()
    end
  end

  describe "list_books/1" do
    setup do
      {:ok, a} = Books.create_book(valid_attrs(%{"title" => "Book A", "author" => "Alice Smith"}))
      {:ok, b} = Books.create_book(valid_attrs(%{"title" => "Book B", "author" => "Bob Jones"}))
      {:ok, c} = Books.create_book(valid_attrs(%{"title" => "Book C", "author" => "alice q"}))
      %{a: a, b: b, c: c}
    end

    test "lists all books ordered by id", %{a: a, b: b, c: c} do
      assert {:ok, books} = Books.list_books()
      assert Enum.map(books, & &1.id) == [a.id, b.id, c.id]
    end

    test "filters by author, case-insensitively" do
      assert {:ok, books} = Books.list_books(author: "ALICE")
      assert length(books) == 2
      assert Enum.all?(books, &String.contains?(String.downcase(&1.author), "alice"))
    end

    test "author filter matches substrings" do
      assert {:ok, books} = Books.list_books(author: "jone")
      assert length(books) == 1
      assert hd(books).title == "Book B"
    end

    test "author filter treats LIKE wildcards as literals" do
      assert {:ok, []} = Books.list_books(author: "%")
      assert {:ok, []} = Books.list_books(author: "_")
    end

    test "returns an empty list when nothing matches" do
      assert {:ok, []} = Books.list_books(author: "Ghost")
    end

    test "no filter option lists everything" do
      assert {:ok, books} = Books.list_books([])
      assert length(books) == 3
    end
  end

  describe "get_book/1" do
    test "returns the book when it exists" do
      {:ok, created} = Books.create_book(valid_attrs())
      assert {:ok, fetched} = Books.get_book(created.id)
      assert fetched == created
    end

    test "returns :not_found for a missing id" do
      assert Books.get_book(99_999) == {:error, :not_found}
    end
  end

  describe "update_book/2" do
    test "updates only the provided fields" do
      {:ok, created} = Books.create_book(valid_attrs())

      assert {:ok, updated} = Books.update_book(created.id, %{"title" => "Renamed"})

      assert updated.id == created.id
      assert updated.title == "Renamed"
      assert updated.author == "Jane Doe"
      assert updated.year == 2024
      assert updated.isbn == "978-3-16-148410-0"
    end

    test "can clear an optional field with nil" do
      {:ok, created} = Books.create_book(valid_attrs())
      assert {:ok, updated} = Books.update_book(created.id, %{"isbn" => nil})
      assert updated.isbn == nil
    end

    test "re-validates the merged result" do
      {:ok, created} = Books.create_book(valid_attrs())
      assert Books.update_book(created.id, %{"title" => ""}) == {:error, :title_required}
    end

    test "returns :not_found for a missing id" do
      assert Books.update_book(99_999, %{"title" => "x"}) == {:error, :not_found}
    end
  end

  describe "delete_book/1" do
    test "deletes an existing book and returns it" do
      {:ok, created} = Books.create_book(valid_attrs())

      assert {:ok, deleted} = Books.delete_book(created.id)
      assert deleted.id == created.id

      assert Books.get_book(created.id) == {:error, :not_found}
      assert {:ok, []} = Books.list_books()
    end

    test "returns :not_found for a missing id" do
      assert Books.delete_book(99_999) == {:error, :not_found}
    end
  end
end
