defmodule BookApi.BookTest do
  use ExUnit.Case, async: true

  alias BookApi.Book

  describe "validate/2 in :create mode" do
    test "casts valid attributes" do
      attrs = %{
        "title" => "Dune",
        "author" => "Frank Herbert",
        "year" => 1965,
        "isbn" => "978-0441013593"
      }

      assert {:ok, %{title: "Dune", author: "Frank Herbert", year: 1965, isbn: "978-0441013593"}} ==
               Book.validate(attrs, :create)
    end

    test "defaults optional fields to nil" do
      assert {:ok, params} =
               Book.validate(%{"title" => "Dune", "author" => "Frank Herbert"}, :create)

      assert params.year == nil
      assert params.isbn == nil
    end

    test "trims surrounding whitespace" do
      assert {:ok, params} =
               Book.validate(%{"title" => "  Dune  ", "author" => "\tFrank\n"}, :create)

      assert params.title == "Dune"
      assert params.author == "Frank"
    end

    test "requires a title" do
      assert {:error, errors} = Book.validate(%{"author" => "Frank Herbert"}, :create)
      assert errors["title"] == "is required"
    end

    test "requires an author" do
      assert {:error, errors} = Book.validate(%{"title" => "Dune"}, :create)
      assert errors["author"] == "is required"
    end

    test "reports every problem at once" do
      assert {:error, errors} = Book.validate(%{"year" => "abc"}, :create)
      assert Map.keys(errors) |> Enum.sort() == ["author", "title", "year"]
    end

    test "rejects blank titles" do
      assert {:error, errors} = Book.validate(%{"title" => "   ", "author" => "X"}, :create)
      assert errors["title"] == "cannot be blank"
    end

    test "rejects non-string titles" do
      assert {:error, errors} = Book.validate(%{"title" => 42, "author" => "X"}, :create)
      assert errors["title"] == "must be a string"
    end

    test "coerces digit-string years to integers" do
      assert {:ok, params} =
               Book.validate(%{"title" => "T", "author" => "A", "year" => "1922"}, :create)

      assert params.year == 1922
    end

    test "rejects non-integer years" do
      assert {:error, errors} =
               Book.validate(%{"title" => "T", "author" => "A", "year" => "yesterday"}, :create)

      assert errors["year"] == "must be an integer"
    end

    test "normalises blank ISBNs to nil" do
      assert {:ok, params} =
               Book.validate(%{"title" => "T", "author" => "A", "isbn" => ""}, :create)

      assert params.isbn == nil
    end

    test "accepts atom keys" do
      assert {:ok, params} = Book.validate(%{title: "T", author: "A"}, :create)
      assert params.title == "T"
    end

    test "ignores unknown fields" do
      assert {:ok, params} =
               Book.validate(%{"title" => "T", "author" => "A", "publisher" => "Acme"}, :create)

      refute Map.has_key?(params, :publisher)
    end
  end

  describe "validate/2 in :update mode" do
    test "returns only the fields that were sent" do
      assert {:ok, params} = Book.validate(%{"title" => "New title"}, :update)
      assert params == %{title: "New title"}
    end

    test "an empty update is valid" do
      assert {:ok, %{}} = Book.validate(%{}, :update)
    end

    test "does not require title or author when absent" do
      assert {:ok, params} = Book.validate(%{"year" => 2011}, :update)
      assert params == %{year: 2011}
    end

    test "rejects blank titles" do
      assert {:error, errors} = Book.validate(%{"title" => "  "}, :update)
      assert errors["title"] == "cannot be blank"
    end

    test "allows clearing optional fields with null" do
      assert {:ok, params} = Book.validate(%{"year" => nil, "isbn" => nil}, :update)
      assert params == %{year: nil, isbn: nil}
    end
  end
end
