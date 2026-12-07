defmodule BooksTest do
  @moduledoc """
  Unit tests for the BooksAPI.Books domain layer: validation rules and
  CRUD/merge semantics, exercised against the real SQLite repo.
  """

  use ExUnit.Case, async: false

  alias BooksAPI.Books
  alias BooksAPI.Repo

  setup do
    Repo.reset()
    :ok
  end

  defp valid_attrs(overrides \\ %{}) do
    Map.merge(
      %{
        title: "The Left Hand of Darkness",
        author: "Ursula K. Le Guin",
        year: 1969,
        isbn: "978-0441478125"
      },
      overrides
    )
  end

  defp insert_book(overrides \\ %{}) do
    {:ok, book} = Books.create_book(valid_attrs(overrides) |> Map.new(fn {k, v} -> {to_string(k), v} end))
    book
  end

  describe "create_book/1 validation" do
    test "creates a book with all fields" do
      assert {:ok, book} =
               Books.create_book(%{
                 "title" => "Dune",
                 "author" => "Frank Herbert",
                 "year" => 1965,
                 "isbn" => "978-0441013593"
               })

      assert book.id > 0
      assert book.title == "Dune"
      assert book.author == "Frank Herbert"
      assert book.year == 1965
      assert book.isbn == "978-0441013593"
    end

    test "accepts a book with only required fields" do
      assert {:ok, book} = Books.create_book(%{"title" => "Snow Crash", "author" => "Neal Stephenson"})
      assert book.year == nil
      assert book.isbn == nil
    end

    test "rejects a missing title" do
      assert {:error, message} = Books.create_book(%{"author" => " Somebody"})
      assert message =~ "title"
    end

    test "rejects a missing author" do
      assert {:error, message} = Books.create_book(%{"title" => "Some Book"})
      assert message =~ "author"
    end

    test "rejects blank titles and authors" do
      assert {:error, message} = Books.create_book(%{"title" => "   ", "author" => "X"})
      assert message =~ "title"

      assert {:error, message} = Books.create_book(%{"title" => "X", "author" => ""})
      assert message =~ "author"
    end

    test "rejects non-string titles and authors" do
      assert {:error, _message} = Books.create_book(%{"title" => 42, "author" => "X"})
      assert {:error, _message} = Books.create_book(%{"title" => "X", "author" => nil})
    end

    test "rejects non-integer years but accepts whole floats" do
      assert {:error, message} = Books.create_book(%{"title" => "X", "author" => "Y", "year" => "nineteen"})
      assert message =~ "year"

      assert {:ok, book} = Books.create_book(%{"title" => "X", "author" => "Y", "year" => 2001.0})
      assert book.year == 2001
    end

    test "coerces integer ISBNs to strings" do
      assert {:ok, book} =
               Books.create_book(%{"title" => "X", "author" => "Y", "isbn" => 978_0441_013_593})

      assert book.isbn == "9780441013593"
    end
  end

  describe "read operations" do
    test "get_book/1 finds inserted books and returns :error for unknown ids" do
      book = insert_book()
      assert {:ok, found} = Books.get_book(book.id)
      assert found.title == book.title

      assert Books.get_book(book.id + 100_000) == :error
    end

    test "list_books/0 returns every book ordered by id" do
      first = insert_book(%{title: "A"})
      second = insert_book(%{title: "B"})

      titles = Books.list_books() |> Enum.map(& &1.title)
      assert titles == ["A", "B"]
      assert [first.id, second.id] == Books.list_books() |> Enum.map(& &1.id)
    end

    test "list_books_by_author/1 does case-insensitive substring matching" do
      insert_book(%{author: "Ursula K. Le Guin"})
      insert_book(%{author: "Frank Herbert"})

      assert [%{author: "Ursula K. Le Guin"}] = Books.list_books_by_author("le guin")
      assert [%{author: "Ursula K. Le Guin"}] = Books.list_books_by_author("LE GUIN")
      assert [] = Books.list_books_by_author("nobody")
    end

    test "list_books_by_author/1 escapes LIKE metacharacters" do
      insert_book(%{author: "100% Accredited"})
      insert_book(%{author: "a_b"})

      assert [%{author: "100% Accredited"}] = Books.list_books_by_author("100%")
      assert [%{author: "a_b"}] = Books.list_books_by_author("a_b")
      # Literal matching: "%" and "_" match only books whose author
      # contains those characters literally — not every book (which is
      # what unescaped LIKE wildcards would do).
      assert [%{author: "100% Accredited"}] = Books.list_books_by_author("%")
      assert [%{author: "a_b"}] = Books.list_books_by_author("_")
    end
  end

  describe "update_book/2" do
    test "updates provided fields and keeps omitted ones" do
      book = insert_book()

      assert {:ok, updated} = Books.update_book(book.id, %{"year" => 1970})
      assert updated.title == book.title
      assert updated.author == book.author
      assert updated.isbn == book.isbn
      assert updated.year == 1970
    end

    test "clears optional fields on explicit null" do
      book = insert_book()

      assert {:ok, updated} = Books.update_book(book.id, %{"year" => nil, "isbn" => nil})
      assert updated.year == nil
      assert updated.isbn == nil
    end

    test "rejects blanking out required fields" do
      book = insert_book()

      assert {:error, message} = Books.update_book(book.id, %{"title" => ""})
      assert message =~ "title"

      assert {:error, message} = Books.update_book(book.id, %{"author" => nil})
      assert message =~ "author"
    end

    test "returns :not_found for unknown ids" do
      assert Books.update_book(999_999, %{"title" => "Ghost"}) == {:error, :not_found}
    end
  end

  describe "delete_book/1" do
    test "deletes an existing book" do
      book = insert_book()
      assert Books.delete_book(book.id) == :ok
      assert Books.get_book(book.id) == :error
      assert Books.list_books() == []
    end

    test "returns :not_found for unknown ids" do
      assert Books.delete_book(999_999) == :not_found
    end
  end
end