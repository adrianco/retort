defmodule BookApi.RouterTest do
  use ExUnit.Case, async: false

  import Plug.Test
  import Plug.Conn

  alias BookApi.{Router, Store}

  @opts Router.init([])

  setup do
    Store.clear()
    :ok
  end

  defp request(method, path, body \\ nil) do
    conn =
      if body,
        do:
          conn(method, path, Jason.encode!(body))
          |> put_req_header("content-type", "application/json"),
        else: conn(method, path)

    Router.call(conn, @opts)
  end

  defp json(conn), do: Jason.decode!(conn.resp_body)

  @dune %{
    "title" => "Dune",
    "author" => "Frank Herbert",
    "year" => 1965,
    "isbn" => "9780441013593"
  }

  test "GET /health reports ok" do
    conn = request(:get, "/health")
    assert conn.status == 200
    assert json(conn) == %{"status" => "ok"}
  end

  test "full CRUD lifecycle" do
    created = request(:post, "/books", @dune)
    assert created.status == 201
    [location] = get_resp_header(created, "location")
    body = json(created)
    assert location == "/books/#{body["id"]}"
    assert body["title"] == "Dune"

    fetched = request(:get, location)
    assert fetched.status == 200
    assert json(fetched) == body

    updated = request(:put, location, %{"title" => "Dune Messiah", "year" => 1969})
    assert updated.status == 200
    assert json(updated)["title"] == "Dune Messiah"
    assert json(updated)["year"] == 1969
    assert json(updated)["author"] == "Frank Herbert"

    deleted = request(:delete, location)
    assert deleted.status == 204
    assert request(:get, location).status == 404
    assert request(:delete, location).status == 404
  end

  test "GET /books lists and filters by author" do
    request(:post, "/books", @dune)
    request(:post, "/books", %{"title" => "Emma", "author" => "Jane Austen"})

    all = request(:get, "/books")
    assert all.status == 200
    assert length(json(all)) == 2

    filtered = request(:get, "/books?author=Jane%20Austen")
    assert [%{"title" => "Emma"}] = json(filtered)
  end

  test "POST rejects missing title or author with 422" do
    conn = request(:post, "/books", %{"author" => "Anon"})
    assert conn.status == 422
    assert json(conn) == %{"errors" => %{"title" => "is required"}}

    conn = request(:post, "/books", %{"title" => "", "author" => "Anon"})
    assert conn.status == 422
    assert json(conn)["errors"]["title"] == "can't be blank"
  end

  test "POST rejects malformed JSON with 400" do
    conn =
      conn(:post, "/books", "{not json")
      |> put_req_header("content-type", "application/json")
      |> Router.call(@opts)

    assert conn.status == 400
  end

  test "PUT validates the merged result" do
    created = json(request(:post, "/books", @dune))
    conn = request(:put, "/books/#{created["id"]}", %{"year" => "soon"})
    assert conn.status == 422
    assert json(conn)["errors"]["year"] =~ "integer"
  end

  test "non-numeric ids are not found" do
    assert request(:get, "/books/abc").status == 404
    assert request(:put, "/books/abc", %{"title" => "X"}).status == 404
  end

  test "unknown routes return 404" do
    conn = request(:get, "/nope")
    assert conn.status == 404
  end
end
