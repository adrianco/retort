defmodule BooksAPI.RouterTest do
  use ExUnit.Case, async: false

  import Plug.Test
  import Plug.Conn

  alias BooksAPI.Router

  @opts Router.init([])

  setup do
    # Clean the shared test DB via raw delete through the Repo is not exposed
    # for all rows; tests use unique authors and clean up created books.
    :ok
  end

  defp call(method, path, body \\ nil) do
    conn =
      case body do
        nil -> conn(method, path)
        _ -> conn(method, path, body) |> put_req_header("content-type", "application/json")
      end

    Router.call(conn, @opts)
  end

  defp decode(conn), do: Jason.decode!(conn.resp_body)

  test "GET /health" do
    conn = call(:get, "/health")
    assert conn.status == 200
    assert decode(conn) == %{"status" => "ok"}
  end

  test "POST /books creates with 201, then GET by id" do
    conn = call(:post, "/books", Jason.encode!(%{"title" => "Dune", "author" => "Frank Herbert", "year" => 1965, "isbn" => "9780441172719"}))
    assert conn.status == 201
    body = decode(conn)
    assert body["title"] == "Dune" and body["author"] == "Frank Herbert" and body["year"] == 1965
    id = body["id"]

    conn = call(:get, "/books/#{id}")
    assert conn.status == 200
    assert decode(conn)["id"] == id
    assert call(:delete, "/books/#{id}").status == 204
  end

  test "POST /books validates required fields and bad JSON" do
    assert call(:post, "/books", Jason.encode!(%{"title" => "Only Title"})).status == 400
    assert call(:post, "/books", "{not json").status == 400
  end

  test "GET /books lists and filters by author" do
    conn = call(:post, "/books", Jason.encode!(%{"title" => "Router Unique 1", "author" => "RouterAuthorXYZ"}))
    assert conn.status == 201
    id = decode(conn)["id"]

    conn = call(:get, "/books?author=routerauthorxyz")
    assert conn.status == 200
    books = decode(conn)
    assert Enum.any?(books, &(&1["id"] == id))
    assert Enum.all?(books, &String.contains?(String.downcase(&1["author"]), "routerauthorxyz"))

    conn = call(:get, "/books")
    assert conn.status == 200
    assert is_list(decode(conn))
    assert call(:delete, "/books/#{id}").status == 204
  end

  test "PUT updates, DELETE removes, missing ids 404" do
    conn = call(:post, "/books", Jason.encode!(%{"title" => "Before", "author" => "PutAuthor", "year" => 1990}))
    id = decode(conn)["id"]

    conn = call(:put, "/books/#{id}", Jason.encode!(%{"title" => "After", "author" => "PutAuthor"}))
    assert conn.status == 200
    assert decode(conn)["title"] == "After"
    assert decode(conn)["year"] == 1990

    assert call(:get, "/books/999999").status == 404
    assert call(:put, "/books/999999", Jason.encode!(%{"title" => "T", "author" => "A"})).status == 404
    assert call(:delete, "/books/#{id}").status == 204
    assert call(:get, "/books/#{id}").status == 404
    assert call(:delete, "/books/#{id}").status == 404
  end

  test "unknown route returns JSON 404" do
    conn = call(:get, "/nope")
    assert conn.status == 404
    assert decode(conn)["error"]
  end
end
