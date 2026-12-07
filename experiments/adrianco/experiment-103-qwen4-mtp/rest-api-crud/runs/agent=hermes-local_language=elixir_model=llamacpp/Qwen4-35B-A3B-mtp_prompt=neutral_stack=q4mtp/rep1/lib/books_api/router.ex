defmodule BooksAPI.Router do
  @moduledoc """
  HTTP interface for the book collection API.

  Routes:

    * `GET    /health`     - health check
    * `GET    /books`      - list books (optional `?author=` substring filter)
    * `POST   /books`      - create a book
    * `GET    /books/:id`  - fetch one book
    * `PUT    /books/:id`  - update a book (partial: omitted fields unchanged)
    * `DELETE /books/:id`  - delete a book

  All responses are JSON. Errors use `{"error": "<message>"}` with 400 for
  invalid input, 404 for unknown books/routes and 500 for server faults.
  """

  use Plug.Router

  alias BooksAPI.Books

  @max_body_bytes 8_000_000

  plug(:match)
  plug(:dispatch)

  get "/health" do
    send_json(conn, 200, %{status: "ok"})
  end

  get "/books" do
    # No-op on real servers (query params pre-parsed); required for
    # Plug.Test conns, where query_params starts as %Plug.Conn.Unfetched{}.
    conn = Plug.Conn.fetch_query_params(conn)

    case Books.list_books(author: conn.query_params["author"]) do
      {:ok, books} -> send_json(conn, 200, books)
      {:error, _reason} -> send_json(conn, 500, %{error: "internal server error"})
    end
  end

  post "/books" do
    case read_json_body(conn) do
      {:ok, params, conn} ->
        case Books.create_book(params) do
          {:ok, book} ->
            conn
            |> put_resp_header("location", "/books/#{book.id}")
            |> send_json(201, book)

          {:error, reason} ->
            send_book_error(conn, reason)
        end

      {:error, message, conn} ->
        send_json(conn, 400, %{error: message})
    end
  end

  get "/books/:id" do
    case parse_id(id) do
      {:ok, book_id} ->
        case Books.get_book(book_id) do
          {:ok, book} -> send_json(conn, 200, book)
          {:error, :not_found} -> send_json(conn, 404, %{error: "book not found"})
          {:error, _reason} -> send_json(conn, 500, %{error: "internal server error"})
        end

      :error ->
        send_json(conn, 404, %{error: "book not found"})
    end
  end

  put "/books/:id" do
    case parse_id(id) do
      {:ok, book_id} ->
        case read_json_body(conn) do
          {:ok, params, conn} ->
            case Books.update_book(book_id, params) do
              {:ok, book} -> send_json(conn, 200, book)
              {:error, reason} -> send_book_error(conn, reason)
            end

          {:error, message, conn} ->
            send_json(conn, 400, %{error: message})
        end

      :error ->
        send_json(conn, 404, %{error: "book not found"})
    end
  end

  delete "/books/:id" do
    case parse_id(id) do
      {:ok, book_id} ->
        case Books.delete_book(book_id) do
          {:ok, _book} -> send_resp(conn, 204, "")
          {:error, :not_found} -> send_json(conn, 404, %{error: "book not found"})
          {:error, _reason} -> send_json(conn, 500, %{error: "internal server error"})
        end

      :error ->
        send_json(conn, 404, %{error: "book not found"})
    end
  end

  # Catch-all so unmatched routes also get a JSON 404.
  match _ do
    send_json(conn, 404, %{error: "not found"})
  end

  # --- Helpers ---

  defp send_json(conn, status, term) do
    conn
    |> Plug.Conn.put_resp_content_type("application/json")
    |> Plug.Conn.send_resp(status, Jason.encode!(term))
  end

  defp send_book_error(conn, reason) do
    cond do
      reason == :not_found ->
        send_json(conn, 404, %{error: "book not found"})

      reason in [:title_required, :author_required, :invalid_year, :invalid_isbn, :invalid_body] ->
        send_json(conn, 400, %{error: error_message(reason)})

      true ->
        send_json(conn, 500, %{error: "internal server error"})
    end
  end

  defp error_message(:title_required), do: "title is required"
  defp error_message(:author_required), do: "author is required"
  defp error_message(:invalid_year), do: "year must be an integer"
  defp error_message(:invalid_isbn), do: "isbn must be a string"
  defp error_message(:invalid_body), do: "request body must be a JSON object"

  defp parse_id(id) do
    case Integer.parse(id) do
      {value, ""} when value > 0 -> {:ok, value}
      _other -> :error
    end
  end

  # Reads and decodes the request body as a JSON object. Content type is
  # deliberately ignored so JSON bodies work regardless of headers sent.
  defp read_json_body(conn) do
    case Plug.Conn.read_body(conn, length: @max_body_bytes) do
      {:ok, body, conn} ->
        case Jason.decode(body) do
          {:ok, %{} = params} ->
            {:ok, params, conn}

          {:ok, _other} ->
            {:error, "request body must be a JSON object", conn}

          {:error, _reason} ->
            {:error, "request body must be valid JSON", conn}
        end

      {:more, _partial, conn} ->
        {:error, "request body too large", conn}

      {:error, _reason} ->
        {:error, "could not read request body", conn}
    end
  end
end
