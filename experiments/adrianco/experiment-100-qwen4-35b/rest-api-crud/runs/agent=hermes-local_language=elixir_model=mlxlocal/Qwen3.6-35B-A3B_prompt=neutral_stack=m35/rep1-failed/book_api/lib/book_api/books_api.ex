defmodule BookApi.BooksApi do
  @moduledoc """
  Plug router for the Books REST API.
  """

  use Plug.Router

  alias BookApi.Books.BookRepo

  plug Plug.Parsers,
    parsers: [:json],
    json_decoder: Jason,
    length: 1_000_000

  plug :match
  plug :dispatch

  # Health check
  get "/health" do
    conn
    |> put_resp_content_type("application/json")
    |> send_resp(200, Jason.encode!(%{status: "ok"}))
  end

  # List all books (GET /books)
  get "/books" do
    author = conn.query_params["author"]
    books = BookRepo.list(author)
    conn
    |> put_resp_content_type("application/json")
    |> send_resp(200, Jason.encode!(%{books: books}))
  end

  # Create a new book (POST /books)
  post "/books" do
    attrs =
      conn
      |> parse_params()
      |> Map.take(["title", "author", "year", "isbn"])

    case BookRepo.create(attrs) do
      {:ok, book} ->
        conn
        |> put_resp_content_type("application/json")
        |> put_resp_header("location", "/books/#{book.id}")
        |> send_resp(201, Jason.encode!(%{book: book}))

      {:error, changeset} ->
        errors = format_errors(changeset)
        conn
        |> put_resp_content_type("application/json")
        |> send_resp(422, Jason.encode!(%{errors: errors}))
    end
  end

  # Get a single book (GET /books/:id)
  get "/books/:id" do
    case Integer.parse(id) do
      {id_int, ""} ->
        case BookRepo.get!(id_int) do
          {:ok, book} ->
            conn
            |> put_resp_content_type("application/json")
            |> send_resp(200, Jason.encode!(%{book: book}))

          {:error, :not_found} ->
            conn
            |> put_resp_content_type("application/json")
            |> send_resp(404, Jason.encode!(%{error: "Book not found"}))
        end

      _ ->
        conn
        |> put_resp_content_type("application/json")
        |> send_resp(400, Jason.encode!(%{error: "Invalid book ID"}))
    end
  end

  # Update a book (PUT /books/:id)
  put "/books/:id" do
    case Integer.parse(id) do
      {id_int, ""} ->
        attrs =
          conn
          |> parse_params()
          |> Map.take(["title", "author", "year", "isbn"])

        case BookRepo.update(id_int, attrs) do
          {:ok, book} ->
            conn
            |> put_resp_content_type("application/json")
            |> send_resp(200, Jason.encode!(%{book: book}))

          {:error, :not_found} ->
            conn
            |> put_resp_content_type("application/json")
            |> send_resp(404, Jason.encode!(%{error: "Book not found"}))

          {:error, changeset} ->
            errors = format_errors(changeset)
            conn
            |> put_resp_content_type("application/json")
            |> send_resp(422, Jason.encode!(%{errors: errors}))
        end

      _ ->
        conn
        |> put_resp_content_type("application/json")
        |> send_resp(400, Jason.encode!(%{error: "Invalid book ID"}))
    end
  end

  # Delete a book (DELETE /books/:id)
  delete "/books/:id" do
    case Integer.parse(id) do
      {id_int, ""} ->
        case BookRepo.delete(id_int) do
          {:ok, book} ->
            conn
            |> put_resp_content_type("application/json")
            |> send_resp(200, Jason.encode!(%{book: book}))

          {:error, :not_found} ->
            conn
            |> put_resp_content_type("application/json")
            |> send_resp(404, Jason.encode!(%{error: "Book not found"}))
        end

      _ ->
        conn
        |> put_resp_content_type("application/json")
        |> send_resp(400, Jason.encode!(%{error: "Invalid book ID"}))
    end
  end

  # Catch-all for unmatched routes
  match _ do
    conn
    |> put_resp_content_type("application/json")
    |> send_resp(404, Jason.encode!(%{error: "Not found"}))
  end

  defp parse_params(conn) do
    case conn.body_params do
      %Plug.Conn.Unfetched{} -> %{}
      params -> params
    end
  end

  defp format_errors(changeset) do
    Ecto.Changeset.traverse_errors(changeset, fn {msg, opts} ->
      Enum.reduce(opts, msg, fn {key, val}, acc ->
        String.replace(acc, "%{#{key}}", to_string(val))
      end)
    end)
  end
end
