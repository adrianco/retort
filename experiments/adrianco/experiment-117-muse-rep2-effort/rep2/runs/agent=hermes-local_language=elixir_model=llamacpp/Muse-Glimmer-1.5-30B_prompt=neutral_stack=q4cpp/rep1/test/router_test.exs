defmodule BooksApi.RouterTest do
  use ExUnit.Case, async: false

  import Plug.Test
  import Plug.Conn

  @opts BooksApi.Router.init([])

  setup do
    :ok = BooksApi.Repo.reset()
    :ok
  end

  defp call_json(conn) do
    resp = conn.resp_body
    {:ok, decoded} = Jason.decode(resp)
    decoded
  end

  defp post_json(path, params) do
    conn(:post, path, Jason.encode!(params))
    |> put_req_header("content-type", "application/json")
    |> BooksApi.Router.call(@opts)
  end

  test "GET /health" do
    conn = conn(:get, "/health") |> BooksApi.Router.call(@opts)
    assert conn.status == 200
    assert %{"status" => "ok"} = call_json(conn)
  end

  test "POST /books -> 201 and GET /books lists it" do
    conn = post_json("/books", %{"title" => "Dune", "author" => "Frank Herbert", "year" => 1965})
    assert conn.status == 201
    body = call_json(conn)
    assert body["title"] == "Dune"
    assert is_integer(body["id"])

    list = conn(:get, "/books") |> BooksApi.Router.call(@opts)
    assert list.status == 200
    assert [listed] = call_json(list)
    assert listed["id"] == body["id"]
  end

  test "POST /books missing author -> 400" do
    conn = post_json("/books", %{"title" => "Dune"})
    assert conn.status == 400
    assert %{"error" => _} = call_json(conn)
  end

  test "POST /books invalid JSON -> 400" do
    conn =
      conn(:post, "/books", "{not json")
      |> put_req_header("content-type", "application/json")
      |> BooksApi.Router.call(@opts)

    assert conn.status == 400
  end

  test "GET /books?author= filters" do
    post_json("/books", %{"title" => "Dune", "author" => "Frank Herbert"})
    post_json("/books", %{"title" => "Kindred", "author" => "Octavia Butler"})

    conn = conn(:get, "/books?author=octavia") |> BooksApi.Router.call(@opts)
    assert conn.status == 200
    assert [%{"title" => "Kindred"}] = call_json(conn)
  end

  test "GET /books/:id, PUT and DELETE lifecycle, 404s" do
    created = post_json("/books", %{"title" => "Dune", "author" => "Frank Herbert"})
    id = Jason.decode!(created.resp_body)["id"]

    fetched = conn(:get, "/books/#{id}") |> BooksApi.Router.call(@opts)
    assert fetched.status == 200
    assert Jason.decode!(fetched.resp_body)["title"] == "Dune"

    updated =
      conn(:put, "/books/#{id}", Jason.encode!(%{"title" => "Dune Messiah"}))
      |> put_req_header("content-type", "application/json")
      |> BooksApi.Router.call(@opts)

    assert updated.status == 200
    assert Jason.decode!(updated.resp_body)["title"] == "Dune Messiah"

    deleted = conn(:delete, "/books/#{id}") |> BooksApi.Router.call(@opts)
    assert deleted.status == 204

    assert (conn(:get, "/books/#{id}") |> BooksApi.Router.call(@opts)).status == 404
    assert (conn(:get, "/books/999999") |> BooksApi.Router.call(@opts)).status == 404
    assert (conn(:get, "/books/not-a-number") |> BooksApi.Router.call(@opts)).status == 404
    assert (conn(:get, "/unknown") |> BooksApi.Router.call(@opts)).status == 404
  end

  test "PUT missing book -> 404, PUT invalid -> 400" do
    conn =
      conn(:put, "/books/999999", Jason.encode!(%{"title" => "X", "author" => "Y"}))
      |> put_req_header("content-type", "application/json")
      |> BooksApi.Router.call(@opts)

    assert conn.status == 404

    {:ok, created} = BooksApi.Books.create(%{"title" => "Dune", "author" => "Frank Herbert"})

    conn =
      conn(:put, "/books/#{created.id}", Jason.encode!(%{"title" => ""}))
      |> put_req_header("content-type", "application/json")
      |> BooksApi.Router.call(@opts)

    assert conn.status == 400
  end
end
