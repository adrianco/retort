defmodule BooksAPI.BooksTest do
  use ExUnit.Case, async: false

  alias BooksAPI.Books
  alias BooksAPI.Repo

  setup do
    db_path =
      Path.join(System.tmp_dir!(), "books_api_unit-#{System.unique_integer([:positive])}.db")

    start_supervised!({Repo, db_path: db_path})
    on_exit(fn -> File.rm(db_path) end)
    :ok
  end

  defp attrs(overrides \\ %{}) do
    Map.merge(
      %{
        "title" => "The Pragmatic Programmer",
        "author" => "Andrew Hunt",
        "year" => 1999,
        "isbn" => "978-0201616224"
      },
      overrides
    )
  end

  describe "create_book/1" do
    test "creates a book and returns it with an id" do
      assert {:ok, book} = Books.create_book(attrs())
      assert is_integer(book["id"])
      assert book["title"] == "The Pragmatic Programmer"
      assert book["author"] == "Andrew Hunt"
      assert book["year"] == 1999
      assert book["isbn"] == "978-0201616224"
    end

    test "assigns sequential ids" do
      {:ok, first} = Books.create_book(attrs(%{"title" => "Book A"}))
      {:ok, second} = Books.create_book(attrs(%{"title" => "Book B"}))
      assert second["id"] == first["id"] + 1
    end

    test "stores omitted optional fields as null" do
      assert {:ok, book} = Books.create_book(%{"title" => "Dune", "author" => "Frank Herbert"})
      assert book["year"] == nil
      assert book["isbn"] == nil
    end

    test "coerces a numeric-string year to an integer" do
      assert {:ok, book} = Books.create_book(attrs(%{"year" => "2003"}))
      assert book["year"] == 2003
    end

    test "rejects a non-integer year" do
      assert {:error, {:invalid, message}} = Books.create_book(attrs(%{"year" => "soon"}))
      assert message =~ "year"
    end

    test "coerces an integer isbn to a string" do
      assert {:ok, book} = Books.create_book(attrs(%{"isbn" => 12_345}))
      assert book["isbn"] == "12345"
    end

    test "requires a title" do
      assert {:error, {:invalid, message}} =
               Books.create_book(%{"author" => "Someone", "year" => 2020})

      assert message =~ "title"
    end

    test "requires an author" do
      assert {:error, {:invalid, message}} = Books.create_book(%{"title" => "Some Book"})
      assert message =~ "author"
    end

    test "rejects a blank title" do
      assert {:error, {:invalid, message}} = Books.create_book(attrs(%{"title" => "   "}))
      assert message =~ "title"
    end

    test "rejects a null title" do
      assert {:error, {:invalid, _message}} = Books.create_book(attrs(%{"title" => nil}))
    end

    test "rejects a non-string title" do
      assert {:error, {:invalid, _message}} = Books.create_book(attrs(%{"title" => 42}))
    end
  end

  describe "list_books/1 on an empty database" do
    test "returns an empty list" do
      assert {:ok, []} = Books.list_books()
    end
  end

  describe "list_books/1" do
    setup do
      {:ok, dune} =
        Books.create_book(
          attrs(%{"title" => "Dune", "author" => "Frank Herbert", "year" => 1965})
        )

      {:ok, pragmatic} = Books.create_book(attrs())

      {:ok, snow_crash} =
        Books.create_book(
          attrs(%{"title" => "Snow Crash", "author" => "Neal Stephenson"})
        )

      %{dune: dune, pragmatic: pragmatic, snow_crash: snow_crash}
    end

    test "returns every book ordered by id", %{
      dune: dune,
      pragmatic: pragmatic,
      snow_crash: snow_crash
    } do
      assert {:ok, books} = Books.list_books()

      assert Enum.map(books, & &1["id"]) ==
               Enum.map([dune, pragmatic, snow_crash], & &1["id"])
    end

    test "filters by author, case-insensitively" do
      assert {:ok, books} = Books.list_books(author: "frank herbert")
      assert Enum.map(books, & &1["title"]) == ["Dune"]
    end

    test "filters by author substring" do
      assert {:ok, books} = Books.list_books(author: "herbert")
      assert Enum.map(books, & &1["title"]) == ["Dune"]

      assert {:ok, books} = Books.list_books(author: "STEPHENSON")
      assert Enum.map(books, & &1["title"]) == ["Snow Crash"]
    end

    test "a nil or blank filter lists everything" do
      assert {:ok, all} = Books.list_books()
      assert {:ok, everything} = Books.list_books(author: nil)
      assert {:ok, also_everything} = Books.list_books(author: "   ")
      assert length(all) == 3
      assert everything == all
      assert also_everything == all
    end

    test "an unknown author filter returns no books" do
      assert {:ok, []} = Books.list_books(author: "Nobody At All")
    end

    test "treats LIKE wildcards in the filter literally" do
      {:ok, percent_book} =
        Books.create_book(attrs(%{"title" => "100 Percent", "author" => "Alice 100%"}))

      # "%" as a filter matches only authors containing a literal percent.
      assert {:ok, books} = Books.list_books(author: "%")
      assert Enum.map(books, & &1["id"]) == [percent_book["id"]]

      {:ok, underscore_book} =
        Books.create_book(attrs(%{"title" => "Underscored", "author" => "Bob _ Smith"}))

      # "_" as a filter matches only authors containing a literal underscore.
      assert {:ok, books} = Books.list_books(author: "_")
      assert Enum.map(books, & &1["id"]) == [underscore_book["id"]]
    end
  end

  describe "get_book/1" do
    test "returns the book" do
      {:ok, created} = Books.create_book(attrs())
      assert {:ok, fetched} = Books.get_book(created["id"])
      assert fetched == created
    end

    test "returns not_found for a missing id" do
      assert {:error, :not_found} = Books.get_book(999)
    end
  end

  describe "update_book/2" do
    setup do
      {:ok, book} =
        Books.create_book(
          attrs(%{"title" => "Old Title", "author" => "Old Author", "year" => 2000})
        )

      %{book: book}
    end

    test "updates the provided fields", %{book: book} do
      assert {:ok, updated} =
               Books.update_book(book["id"], %{
                 "title" => "New Title",
                 "author" => "New Author",
                 "year" => 2024,
                 "isbn" => "978-1111111111"
               })

      assert updated["id"] == book["id"]
      assert updated["title"] == "New Title"
      assert updated["author"] == "New Author"
      assert updated["year"] == 2024
      assert updated["isbn"] == "978-1111111111"
    end

    test "keeps year and isbn when they are omitted", %{book: book} do
      assert {:ok, updated} =
               Books.update_book(book["id"], %{"title" => "Only Title", "author" => "Only Author"})

      assert updated["title"] == "Only Title"
      assert updated["author"] == "Only Author"
      assert updated["year"] == 2000
      assert updated["isbn"] == "978-0201616224"
    end

    test "clears the year on an explicit null", %{book: book} do
      assert {:ok, updated} =
               Books.update_book(book["id"], %{
                 "title" => "T",
                 "author" => "A",
                 "year" => nil
               })

      assert updated["year"] == nil
    end

    test "rejects a missing title and leaves the book unchanged", %{book: book} do
      assert {:error, {:invalid, message}} = Books.update_book(book["id"], %{"author" => "A"})
      assert message =~ "title"

      assert {:ok, unchanged} = Books.get_book(book["id"])
      assert unchanged["title"] == "Old Title"
    end

    test "rejects a blank author", %{book: book} do
      assert {:error, {:invalid, message}} =
               Books.update_book(book["id"], %{"title" => "T", "author" => ""})

      assert message =~ "author"
    end

    test "returns not_found for a missing id" do
      assert {:error, :not_found} = Books.update_book(999, %{"title" => "T", "author" => "A"})
    end
  end

  describe "delete_book/1" do
    test "deletes the book and returns it" do
      {:ok, created} = Books.create_book(attrs())
      assert {:ok, deleted} = Books.delete_book(created["id"])
      assert deleted == created
      assert {:error, :not_found} = Books.get_book(created["id"])
    end

    test "returns not_found for a missing id" do
      assert {:error, :not_found} = Books.delete_book(999)
    end

    test "deleting the same book twice is not_found the second time" do
      {:ok, created} = Books.create_book(attrs())
      assert {:ok, _deleted} = Books.delete_book(created["id"])
      assert {:error, :not_found} = Books.delete_book(created["id"])
    end
  end
end