defmodule BookApi.RouterTest do
  use ExUnit.Case, async: false

  import Plug.Conn
  import Plug.Test

  alias BookApi.StoreCase

  setup do
    StoreCase.start_fresh_store()
    :ok
  end

  ## Helpers

  defp request(method, path, body \\ nil) do
    conn =
      case body do
        nil ->
          conn(method, path)

        body when is_binary(body) ->
          conn(method, path, body)
          |> put_req_header("content-type", "application/json")

        term ->
          conn(method, path, Jason.encode!(term))
          |> put_req_header("content-type", "application/json")
      end

    BookApi.Router.call(conn, BookApi.Router.init([]))
  end

  defp body_json(conn), do: Jason.decode!(conn.resp_body)

  defp create_book(attrs) do
    request(:post, "/books", attrs)
  end

  ## Health

  test "GET /health returns 200 with an ok status" do
    conn = request(:get, "/health")

    assert conn.status == 200
    assert body_json(conn) == %{"status" => "ok"}
    assert hd(get_resp_header(conn, "content-type")) =~ "application/json"
  end

  test "HEAD /health returns 200 with an empty body" do
    conn = request(:head, "/health")

    assert conn.status == 200
    assert conn.resp_body == ""
  end

  ## POST /books

  test "POST /books creates a book and returns 201 with a Location header" do
    conn =
      create_book(%{
        title: "The Hobbit",
        author: "J.R.R. Tolkien",
        year: 1937,
        isbn: "978-0261103283"
      })

    assert conn.status == 201
    assert ["/books/1"] == get_resp_header(conn, "location")

    book = body_json(conn)
    assert book["id"] == 1
    assert book["title"] == "The Hobbit"
    assert book["author"] == "J.R.R. Tolkien"
    assert book["year"] == 1937
    assert book["isbn"] == "978-0261103283"
    assert is_binary(book["inserted_at"])
    assert is_binary(book["updated_at"])
  end

  test "POST /books works with only the required fields" do
    conn = create_book(%{title: "Dune", author: "Frank Herbert"})

    assert conn.status == 201

    book = body_json(conn)
    assert book["year"] == nil
    assert book["isbn"] == nil
  end

  test "POST /books rejects a missing title with 400 and field errors" do
    conn = create_book(%{author: "Ursula K. Le Guin", year: 1969})

    assert conn.status == 400
    assert %{"errors" => %{"title" => message}} = body_json(conn)
    assert message =~ "required"
  end

  test "POST /books rejects a missing author" do
    conn = create_book(%{title: "The Dispossessed"})

    assert conn.status == 400
    assert %{"errors" => %{"author" => _}} = body_json(conn)
  end

  test "POST /books rejects blank titles" do
    conn = create_book(%{title: "   ", author: "Someone"})

    assert conn.status == 400
    assert %{"errors" => %{"title" => _}} = body_json(conn)
  end

  test "POST /books rejects a non-integer year" do
    conn = create_book(%{title: "T", author: "A", year: "sometime"})

    assert conn.status == 400
    assert %{"errors" => %{"year" => _}} = body_json(conn)
  end

  test "POST /books coerces a digit-string year" do
    conn = create_book(%{title: "T", author: "A", year: "1999"})

    assert conn.status == 201
    assert body_json(conn)["year"] == 1999
  end

  test "POST /books rejects malformed JSON" do
    conn = request(:post, "/books", "{not json at all")

    assert conn.status == 400
    assert %{"error" => message} = body_json(conn)
    assert message =~ "JSON"
  end

  test "POST /books rejects a JSON body that is not an object" do
    conn = request(:post, "/books", "[1, 2, 3]")

    assert conn.status == 400
    assert %{"error" => _} = body_json(conn)
  end

  test "POST /books ignores unknown fields" do
    conn = create_book(%{title: "T", author: "A", publisher: "Acme", bogus: true})

    assert conn.status == 201
  end

  ## GET /books

  test "GET /books returns an empty list when there are no books" do
    conn = request(:get, "/books")

    assert conn.status == 200
    assert body_json(conn) == []
  end

  test "GET /books lists every book" do
    create_book(%{title: "A", author: "Ann Author"})
    create_book(%{title: "B", author: "Bob Bookwise"})

    conn = request(:get, "/books")

    assert conn.status == 200
    assert Enum.map(body_json(conn), & &1["title"]) == ["A", "B"]
  end

  test "GET /books?author= filters case-insensitively by substring" do
    create_book(%{title: "The Hobbit", author: "J.R.R. Tolkien"})
    create_book(%{title: "Neuromancer", author: "William Gibson"})

    conn = request(:get, "/books?author=tolki")
    books = body_json(conn)

    assert conn.status == 200
    assert length(books) == 1
    assert hd(books)["title"] == "The Hobbit"
  end

  test "GET /books?author= with no matches returns an empty list" do
    create_book(%{title: "A", author: "Someone"})

    conn = request(:get, "/books?author=nobody")

    assert conn.status == 200
    assert body_json(conn) == []
  end

  ## GET /books/:id

  test "GET /books/:id returns the book" do
    create_book(%{
      title: "The Left Hand of Darkness",
      author: "Ursula K. Le Guin",
      year: 1969
    })

    conn = request(:get, "/books/1")

    assert conn.status == 200
    assert body_json(conn)["title"] == "The Left Hand of Darkness"
  end

  test "GET /books/:id returns 404 for an unknown book" do
    conn = request(:get, "/books/999")

    assert conn.status == 404
    assert %{"error" => message} = body_json(conn)
    assert message =~ "not found"
  end

  test "GET /books/:id returns 400 for a non-integer id" do
    conn = request(:get, "/books/not-a-number")

    assert conn.status == 400
    assert %{"error" => _} = body_json(conn)
  end

  ## PUT /books/:id

  test "PUT /books/:id updates only the fields that are sent" do
    create_book(%{title: "Old Title", author: "Author One", year: 2000, isbn: "123"})

    conn = request(:put, "/books/1", %{title: "New Title", year: 2024})

    assert conn.status == 200

    book = body_json(conn)
    assert book["title"] == "New Title"
    assert book["year"] == 2024
    assert book["author"] == "Author One"
    assert book["isbn"] == "123"
  end

  test "PUT /books/:id with an empty object leaves the book unchanged" do
    create_book(%{title: "T", author: "A"})

    conn = request(:put, "/books/1", %{})

    assert conn.status == 200
    assert body_json(conn)["title"] == "T"
  end

  test "PUT /books/:id can clear optional fields with null" do
    create_book(%{title: "T", author: "A", year: 1999, isbn: "456"})

    conn = request(:put, "/books/1", %{year: nil, isbn: nil})

    assert conn.status == 200

    book = body_json(conn)
    assert book["year"] == nil
    assert book["isbn"] == nil
  end

  test "PUT /books/:id returns 404 for an unknown book" do
    conn = request(:put, "/books/999", %{title: "X"})

    assert conn.status == 404
  end

  test "PUT /books/:id rejects a blank title" do
    create_book(%{title: "T", author: "A"})

    conn = request(:put, "/books/1", %{title: "  "})

    assert conn.status == 400
    assert %{"errors" => %{"title" => _}} = body_json(conn)
  end

  ## DELETE /books/:id

  test "DELETE /books/:id removes the book and returns 204" do
    create_book(%{title: "T", author: "A"})

    conn = request(:delete, "/books/1")

    assert conn.status == 204
    assert conn.resp_body == ""

    assert request(:get, "/books/1").status == 404
    assert body_json(request(:get, "/books")) == []
  end

  test "DELETE /books/:id returns 404 for an unknown book" do
    conn = request(:delete, "/books/999")

    assert conn.status == 404
  end

  ## Catch-all

  test "unknown routes get a JSON 404" do
    conn = request(:get, "/nope")

    assert conn.status == 404
    assert %{"error" => _} = body_json(conn)
  end
end
