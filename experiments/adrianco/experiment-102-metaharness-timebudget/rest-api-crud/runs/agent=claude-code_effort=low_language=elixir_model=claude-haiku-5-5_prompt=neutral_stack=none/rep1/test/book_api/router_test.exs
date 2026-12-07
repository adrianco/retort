defmodule BookApi.RouterTest do
  use ExUnit.Case, async: false
  import Plug.Test

  alias BookApi.{Repo, Router}
  alias BookApi.Books.Book

  @opts Router.init([])

  setup do
    Repo.delete_all(Book)
    :ok
  end

  defp request(method, path, body \\ nil) do
    conn = conn(method, path, body && Jason.encode!(body))

    conn =
      if body, do: Plug.Conn.put_req_header(conn, "content-type", "application/json"), else: conn

    Router.call(conn, @opts)
  end

  defp json_body(conn), do: Jason.decode!(conn.resp_body)

  test "GET /health returns ok" do
    conn = request(:get, "/health")
    assert conn.status == 200
    assert json_body(conn) == %{"status" => "ok"}
  end

  test "POST /books creates a book and returns 201" do
    conn =
      request(:post, "/books", %{"title" => "Dune", "author" => "Frank Herbert", "year" => 1965})

    assert conn.status == 201
    body = json_body(conn)
    assert body["id"]
    assert body["title"] == "Dune"
    assert ["application/json" <> _] = Plug.Conn.get_resp_header(conn, "content-type")
  end

  test "POST /books returns 422 with field errors when title/author missing" do
    conn = request(:post, "/books", %{"year" => 1965})
    assert conn.status == 422
    assert %{"errors" => %{"title" => _, "author" => _}} = json_body(conn)
  end

  test "POST /books returns 400 for malformed JSON" do
    conn =
      conn(:post, "/books", "{not json")
      |> Plug.Conn.put_req_header("content-type", "application/json")
      |> Router.call(@opts)

    assert conn.status == 400
  end

  test "GET /books lists books and filters by author" do
    request(:post, "/books", %{"title" => "Dune", "author" => "Frank Herbert"})
    request(:post, "/books", %{"title" => "Emma", "author" => "Jane Austen"})

    assert length(json_body(request(:get, "/books"))) == 2

    filtered = json_body(request(:get, "/books?author=Jane%20Austen"))
    assert [%{"title" => "Emma"}] = filtered
  end

  test "GET /books/:id returns the book or 404" do
    %{"id" => id} = json_body(request(:post, "/books", %{"title" => "Dune", "author" => "FH"}))

    assert request(:get, "/books/#{id}").status == 200
    assert request(:get, "/books/999999").status == 404
    assert request(:get, "/books/abc").status == 404
  end

  test "PUT /books/:id updates fields and validates" do
    %{"id" => id} = json_body(request(:post, "/books", %{"title" => "Dune", "author" => "FH"}))

    conn = request(:put, "/books/#{id}", %{"title" => "Dune Messiah"})
    assert conn.status == 200
    assert json_body(conn)["title"] == "Dune Messiah"

    assert request(:put, "/books/#{id}", %{"title" => ""}).status == 422
    assert request(:put, "/books/999999", %{"title" => "X"}).status == 404
  end

  test "DELETE /books/:id removes the book" do
    %{"id" => id} = json_body(request(:post, "/books", %{"title" => "Dune", "author" => "FH"}))

    assert request(:delete, "/books/#{id}").status == 204
    assert request(:get, "/books/#{id}").status == 404
    assert request(:delete, "/books/#{id}").status == 404
  end

  test "duplicate ISBN returns 409" do
    book = %{"title" => "Dune", "author" => "FH", "isbn" => "0441013597"}
    assert request(:post, "/books", book).status == 201
    assert request(:post, "/books", book).status == 409
  end

  test "unknown routes return JSON 404" do
    conn = request(:get, "/nope")
    assert conn.status == 404
    assert json_body(conn) == %{"error" => "not found"}
  end
end
