defmodule BooksTest do
  use ExUnit.Case
  @moduletag :tmp_dir
  setup %{tmp_dir: dir} do
    start_supervised!({Books.Store, Path.join(dir, "test.dets")})
    :ok
  end

  defp api(method, path, data \\ nil) do
    conn = Plug.Test.conn(method, path, JSON.encode!(data)) |> Books.Router.call([])
    {conn.status, JSON.decode!(conn.resp_body)}
  end

  @book %{title: "Kindred", author: "Butler", year: 1979, isbn: "012"}
  test "lifecycle" do
    assert {201, %{"id" => id} = book} = api(:post, "/books", @book)
    path = "/books/#{id}"
    assert {200, ^book} = api(:get, path)

    assert {200, %{"title" => "Edited", "author" => "Butler"}} =
             api(:put, path, %{title: "Edited"})

    assert {200, _} = api(:delete, path)
    assert {404, _} = api(:get, path)
  end

  test "filter" do
    {201, b} = api(:post, "/books", @book)
    api(:post, "/books", %{@book | author: "Other"})
    assert {200, [_, _]} = api(:get, "/books")
    assert {200, [^b]} = api(:get, "/books?author=Butler")
  end

  test "validation" do
    for data <- [%{title: "A"}, %{author: "B"}, %{@book | title: " "}] do
      assert {422, _} = api(:post, "/books", data)
    end

    assert {200, []} = api(:get, "/books")
  end

  test "health", do: assert({200, %{"status" => "ok"}} = api(:get, "/health"))

  test "books survive reopening the database", %{tmp_dir: dir} do
    {201, b} = api(:post, "/books", @book)
    stop_supervised!(Books.Store)
    start_supervised!({Books.Store, Path.join(dir, "test.dets")})
    assert {200, [^b]} = api(:get, "/books")
  end
end
