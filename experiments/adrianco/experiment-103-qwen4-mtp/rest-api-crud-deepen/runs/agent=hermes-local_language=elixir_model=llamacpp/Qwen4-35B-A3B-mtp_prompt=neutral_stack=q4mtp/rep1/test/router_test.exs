defmodule BooksAPI.RouterTest do
  use ExUnit.Case, async: false

  import Plug.Test
  import Plug.Conn

  alias BooksAPI.Books
  alias BooksAPI.Repo

  setup do
    db_path =
      Path.join(System.tmp_dir!(), "books_api_router-#{System.unique_integer([:positive])}.db")

    start_supervised!({Repo, db_path: db_path})
    on_exit(fn -> File.rm(db_path) end)
    :ok
  end

  defp call(conn) do
    BooksAPI.Router.call(conn, [])
  end

  defp json_conn(method, path, body) do
    conn(method, path, body || "")
    |> put_req_header("content-type", "application/json")
  end

  defp decoded_body(conn) do
    Jason.decode!(conn.resp_body)
  end

  defp seed_book(overrides \\ %{}) do
    {:ok, book} =
      Books.create_book(
        Map.merge(
          %{
            "title" => "Dune",
            "author" => "Frank Herbert",
            "year" => 1965,
            "isbn" => "978-0441172719"
          },
          overrides
        )
      )

    book
  end

  describe "GET /health" do
    test "returns 200 with a JSON status payload" do
      conn = call(conn(:get, "/health"))
      assert conn.status == 200
      assert decoded_body(conn) == %{"status" => "ok"}
      assert get_resp_header(conn, "content-type") |> hd() |> String.starts_with?("application/json")
    end
  end

  describe "POST /books" do
    test "creates a book and returns 201 with the stored record" do
      payload =
        Jason.encode!(%{
          "title" => "The Left Hand of Darkness",
          "author" => "Ursula K. Le Guin",
          "year" => 1969,
          "isbn" => "978-0441478125"
        })

      conn = call(json_conn(:post, "/books", payload))
      assert conn.status == 201

      book = decoded_body(conn)
      assert book["id"] == 1
      assert book["title"] == "The Left Hand of Darkness"
      assert book["author"] == "Ursula K. Le Guin"
      assert book["year"] == 1969
      assert book["isbn"] == "978-0441478125"
    end

    test "rejects a payload without a title with 400" do
      conn = call(json_conn(:post, "/books", Jason.encode!(%{"author" => "Nobody"})))
      assert conn.status == 400
      assert decoded_body(conn)["error"] =~ "title"
    end

    test "rejects a payload without an author with 400" do
      conn = call(json_conn(:post, "/books", Jason.encode!(%{"title" => "Bookless"})))
      assert conn.status == 400
      assert decoded_body(conn)["error"] =~ "author"
    end

    test "rejects malformed JSON with 400" do
      conn = call(json_conn(:post, "/books", "{not json"))
      assert conn.status == 400
      assert decoded_body(conn)["error"] =~ "JSON"
    end

    test "rejects an empty body with 400" do
      conn = call(json_conn(:post, "/books", ""))
      assert conn.status == 400
    end

    test "rejects a JSON array body with 400" do
      conn = call(json_conn(:post, "/books", "[1, 2, 3]"))
      assert conn.status == 400
    end
  end

  describe "GET /books" do
    test "lists all books as a JSON array" do
      seed_book(%{"title" => "Dune"})
      seed_book(%{"title" => "Snow Crash", "author" => "Neal Stephenson"})

      conn = call(conn(:get, "/books"))
      assert conn.status == 200

      books = decoded_body(conn)
      assert is_list(books)
      assert length(books) == 2
      assert Enum.map(books, & &1["title"]) == ["Dune", "Snow Crash"]
    end

    test "filters by the author query parameter (case-insensitive substring)" do
      seed_book(%{"title" => "Dune"})
      seed_book(%{"title" => "Snow Crash", "author" => "Neal Stephenson"})

      conn = call(conn(:get, "/books?author=herbert"))
      assert conn.status == 200

      books = decoded_body(conn)
      assert length(books) == 1
      assert hd(books)["title"] == "Dune"
    end

    test "an empty author filter lists everything" do
      seed_book()
      conn = call(conn(:get, "/books?author="))
      assert conn.status == 200
      assert length(decoded_body(conn)) == 1
    end
  end

  describe "GET /books/:id" do
    test "returns the book with 200" do
      book = seed_book()
      conn = call(conn(:get, "/books/#{book["id"]}"))
      assert conn.status == 200
      assert decoded_body(conn) == book
    end

    test "returns 404 for a missing book" do
      conn = call(conn(:get, "/books/999"))
      assert conn.status == 404
      assert decoded_body(conn)["error"] =~ "not found"
    end

    test "returns 400 for a non-numeric id" do
      conn = call(conn(:get, "/books/abc"))
      assert conn.status == 400
      assert decoded_body(conn)["error"] =~ "id"
    end
  end

  describe "PUT /books/:id" do
    test "updates the book and returns 200 with the new record" do
      book = seed_book()

      payload =
        Jason.encode!(%{
          "title" => "Dune (Reissue)",
          "author" => "Frank Herbert",
          "year" => 1990,
          "isbn" => "978-0441172719"
        })

      conn = call(json_conn(:put, "/books/#{book["id"]}", payload))
      assert conn.status == 200

      updated = decoded_body(conn)
      assert updated["id"] == book["id"]
      assert updated["title"] == "Dune (Reissue)"
      assert updated["year"] == 1990
    end

    test "keeps year/isbn when the payload omits them" do
      book = seed_book()
      payload = Jason.encode!(%{"title" => "Dune", "author" => "Frank Herbet"})

      conn = call(json_conn(:put, "/books/#{book["id"]}", payload))
      assert conn.status == 200

      updated = decoded_body(conn)
      assert updated["year"] == 1965
      assert updated["isbn"] == "978-0441172719"
    end

    test "rejects a payload without a title with 400 and leaves the book unchanged" do
      book = seed_book()
      payload = Jason.encode!(%{"author" => "Someone Else"})

      conn = call(json_conn(:put, "/books/#{book["id"]}", payload))
      assert conn.status == 400

      fetched = call(conn(:get, "/books/#{book["id"]}"))
      assert decoded_body(fetched)["title"] == "Dune"
    end

    test "returns 404 for a missing book" do
      payload = Jason.encode!(%{"title" => "T", "author" => "A"})
      conn = call(json_conn(:put, "/books/999", payload))
      assert conn.status == 404
    end

    test "returns 400 for malformed JSON" do
      book = seed_book()
      conn = call(json_conn(:put, "/books/#{book["id"]}", "nope"))
      assert conn.status == 400
    end

    test "returns 400 for a non-numeric id" do
      payload = Jason.encode!(%{"title" => "T", "author" => "A"})
      conn = call(json_conn(:put, "/books/not-an-id", payload))
      assert conn.status == 400
    end
  end

  describe "DELETE /books/:id" do
    test "deletes the book with 204 and an empty body" do
      book = seed_book()
      conn = call(conn(:delete, "/books/#{book["id"]}"))
      assert conn.status == 204
      assert conn.resp_body == ""

      fetched = call(conn(:get, "/books/#{book["id"]}"))
      assert fetched.status == 404
    end

    test "returns 404 for a missing book" do
      conn = call(conn(:delete, "/books/999"))
      assert conn.status == 404
      assert decoded_body(conn)["error"] =~ "not found"
    end

    test "returns 400 for a non-numeric id" do
      conn = call(conn(:delete, "/books/xyz"))
      assert conn.status == 400
    end
  end

  describe " unmatched routes" do
    test "returns a JSON 404" do
      conn = call(conn(:get, "/nope"))
      assert conn.status == 404
      assert decoded_body(conn)["error"] =~ "not found"
    end
  end
end