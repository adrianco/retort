defmodule BookApi.RouterTest do
  @moduledoc """
  Integration tests for the HTTP layer: each test drives the real
  `BookApi.Router` pipeline (matching, parsing, validation, status codes,
  JSON bodies) with `Plug.Test` connections against the live repo.
  """

  use BookApi.DataCase

  import Plug.Test
  import Plug.Conn

  alias BookApi.Books
  alias BookApi.Router

  defp call(conn, opts \\ []) do
    Router.call(conn, opts)
  end

  defp json_conn(method, path, body \\ nil) do
    conn(method, path, body)
    |> put_req_header("content-type", "application/json")
    |> call()
  end

  defp decoded(conn), do: Jason.decode!(conn.resp_body)

  describe "GET /health" do
    test "returns 200 with a JSON status payload" do
      conn = call(conn(:get, "/health"))

      assert conn.status == 200
      assert ["application/json" <> _] = get_resp_header(conn, "content-type")
      assert decoded(conn) == %{"status" => "ok"}
    end
  end

  describe "POST /books" do
    test "creates a book, returns 201, the book, and a Location header" do
      body =
        Jason.encode!(%{
          "title" => "Neuromancer",
          "author" => "William Gibson",
          "year" => 1984,
          "isbn" => "978-0441569564"
        })

      conn = json_conn(:post, "/books", body)

      assert conn.status == 201
      assert ["application/json" <> _] = get_resp_header(conn, "content-type")

      book = decoded(conn)
      assert book["title"] == "Neuromancer"
      assert book["author"] == "William Gibson"
      assert book["year"] == 1984
      assert book["isbn"] == "978-0441569564"
      assert is_integer(book["id"])

      assert [location] = get_resp_header(conn, "location")
      assert location == "/books/#{book["id"]}"

      # and it is actually persisted
      assert {:ok, persisted} = Books.get(book["id"])
      assert persisted.title == "Neuromancer"
    end

    test "returns 422 with field errors when title is missing" do
      conn = json_conn(:post, "/books", Jason.encode!(%{"author" => "Nobody"}))

      assert conn.status == 422
      assert decoded(conn) == %{"errors" => %{"title" => "is required"}}
    end

    test "returns 422 with field errors when author is missing" do
      conn = json_conn(:post, "/books", Jason.encode!(%{"title" => "Nameless"}))

      assert conn.status == 422
      assert decoded(conn) == %{"errors" => %{"author" => "is required"}}
    end

    test "returns 400 when the body is not valid JSON" do
      conn = json_conn(:post, "/books", "{not json at all")

      assert conn.status == 400
      assert %{"error" => message} = decoded(conn)
      assert message =~ "JSON"
    end

    test "returns 400 when the body is a JSON non-object" do
      conn = json_conn(:post, "/books", "[1, 2, 3]")

      assert conn.status == 400
    end
  end

  describe "GET /books" do
    test "returns all books as a JSON array" do
      {:ok, _a} = Books.create(%{"title" => "A", "author" => "Alice"})
      {:ok, _b} = Books.create(%{"title" => "B", "author" => "Bob"})

      conn = call(conn(:get, "/books"))

      assert conn.status == 200
      books = decoded(conn)
      assert is_list(books)
      assert length(books) == 2
      assert Enum.map(books, & &1["title"]) == ["A", "B"]
    end

    test "returns an empty array when there are no books" do
      conn = call(conn(:get, "/books"))

      assert conn.status == 200
      assert decoded(conn) == []
    end

    test "filters by the author query parameter (case-insensitive)" do
      {:ok, _} = Books.create(%{"title" => "Dune", "author" => "Frank Herbert"})
      {:ok, _} = Books.create(%{"title" => "Solaris", "author" => "Stanislaw Lem"})

      conn = call(conn(:get, "/books?author=herbert"))

      assert conn.status == 200
      books = decoded(conn)
      assert length(books) == 1
      assert hd(books)["title"] == "Dune"
    end
  end

  describe "GET /books/:id" do
    test "returns the book" do
      {:ok, book} = Books.create(%{"title" => "Solaris", "author" => "Stanislaw Lem"})

      conn = call(conn(:get, "/books/#{book.id}"))

      assert conn.status == 200
      assert decoded(conn)["title"] == "Solaris"
    end

    test "returns 404 for an unknown id" do
      conn = call(conn(:get, "/books/424242"))

      assert conn.status == 404
      assert decoded(conn) == %{"error" => "book not found"}
    end

    test "returns 400 for a non-integer id" do
      conn = call(conn(:get, "/books/not-a-number"))

      assert conn.status == 400
      assert %{"error" => message} = decoded(conn)
      assert message =~ "integer"
    end
  end

  describe "PUT /books/:id" do
    test "updates the book and returns 200 with the new state" do
      {:ok, book} = Books.create(%{"title" => "Old", "author" => "Alice", "year" => 2001})

      conn = json_conn(:put, "/books/#{book.id}", Jason.encode!(%{"title" => "New"}))

      assert conn.status == 200
      updated = decoded(conn)
      assert updated["id"] == book.id
      assert updated["title"] == "New"
      assert updated["author"] == "Alice"
      assert updated["year"] == 2001
    end

    test "returns 404 for an unknown id" do
      conn = json_conn(:put, "/books/424242", Jason.encode!(%{"title" => "New"}))

      assert conn.status == 404
      assert decoded(conn) == %{"error" => "book not found"}
    end

    test "returns 422 when the update payload is invalid" do
      {:ok, book} = Books.create(%{"title" => "Old", "author" => "Alice"})

      conn = json_conn(:put, "/books/#{book.id}", Jason.encode!(%{"title" => "  "}))

      assert conn.status == 422
      assert decoded(conn) == %{"errors" => %{"title" => "must not be blank"}}
    end

    test "returns 400 for a malformed body" do
      {:ok, book} = Books.create(%{"title" => "Old", "author" => "Alice"})

      conn = json_conn(:put, "/books/#{book.id}", "nope")

      assert conn.status == 400
    end
  end

  describe "DELETE /books/:id" do
    test "deletes the book and returns 204 with no body" do
      {:ok, book} = Books.create(%{"title" => "Gone", "author" => "Alice"})

      conn = call(conn(:delete, "/books/#{book.id}"))

      assert conn.status == 204
      assert conn.resp_body == ""

      assert {:error, :not_found} = Books.get(book.id)
    end

    test "returns 404 for an unknown id" do
      conn = call(conn(:delete, "/books/424242"))

      assert conn.status == 404
      assert decoded(conn) == %{"error" => "book not found"}
    end
  end

  describe "unknown routes" do
    test "return a JSON 404" do
      conn = call(conn(:get, "/no/such/route"))

      assert conn.status == 404
      assert decoded(conn) == %{"error" => "not found"}
    end

    test "return a JSON 404 for an unsupported method on a known path" do
      conn = call(conn(:patch, "/books/1"))

      assert conn.status == 404
    end
  end
end