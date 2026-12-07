defmodule BooksAPI.Router do
  @moduledoc """
  HTTP interface for the book collection API.

  ## Routes

    * `GET    /health`    — liveness probe
    * `POST   /books`     — create a book (`title` and `author` required)
    * `GET    /books`     — list books, optional `?author=` filter
    * `GET    /books/:id` — fetch one book
    * `PUT    /books/:id` — update a book (partial updates allowed)
    * `DELETE /books/:id` — delete a book

  Every response is JSON; errors use the shape `{"error": "<message>"}`.
  """

  use Plug.Router

  require Logger

  alias BooksAPI.Books

  # Refuse absurdly large request bodies instead of buffering them forever.
  @max_body_bytes 10_000_000

  plug(:match)
  plug(:dispatch)

  get "/health" do
    send_json(conn, 200, %{status: "ok"})
  end

  get "/books" do
    conn = Plug.Conn.fetch_query_params(conn)

    case Books.list_books(conn.query_params["author"]) do
      {:ok, books} ->
        send_json(conn, 200, books)

      {:error, {:storage, reason}} ->
        internal_error(conn, reason)
    end
  end

  post "/books" do
    case fetch_json_body(conn) do
      {:ok, params, conn} ->
        case Books.create_book(params) do
          {:ok, book} ->
            send_json(conn, 201, book)

          {:error, :invalid, message} ->
            send_json(conn, 400, %{error: message})

          {:error, {:storage, reason}} ->
            internal_error(conn, reason)
        end

      {:error, conn} ->
        conn
    end
  end

  get "/books/:id" do
    case parse_id(id) do
      {:ok, book_id} ->
        case Books.get_book(book_id) do
          {:ok, book} ->
            send_json(conn, 200, book)

          {:error, :not_found} ->
            send_json(conn, 404, %{error: "book not found"})

          {:error, {:storage, reason}} ->
            internal_error(conn, reason)
        end

      :error ->
        send_json(conn, 404, %{error: "book not found"})
    end
  end

  put "/books/:id" do
    case parse_id(id) do
      {:ok, book_id} ->
        case fetch_json_body(conn) do
          {:ok, params, conn} ->
            case Books.update_book(book_id, params) do
              {:ok, book} ->
                send_json(conn, 200, book)

              {:error, :not_found} ->
                send_json(conn, 404, %{error: "book not found"})

              {:error, :invalid, message} ->
                send_json(conn, 400, %{error: message})

              {:error, {:storage, reason}} ->
                internal_error(conn, reason)
            end

          {:error, conn} ->
            conn
        end

      :error ->
        send_json(conn, 404, %{error: "book not found"})
    end
  end

  delete "/books/:id" do
    case parse_id(id) do
      {:ok, book_id} ->
        case Books.delete_book(book_id) do
          {:ok, _book} ->
            Plug.Conn.send_resp(conn, 204, "")

          {:error, :not_found} ->
            send_json(conn, 404, %{error: "book not found"})

          {:error, {:storage, reason}} ->
            internal_error(conn, reason)
        end

      :error ->
        send_json(conn, 404, %{error: "book not found"})
    end
  end

  # Catch-all for unknown routes and unsupported methods.
  match _ do
    send_json(conn, 404, %{error: "not found"})
  end

  ## Helpers

  defp parse_id(value) do
    case Integer.parse(value) do
      {id, ""} when id > 0 -> {:ok, id}
      _ -> :error
    end
  end

  # Reads and decodes a JSON object request body. Returns `{:ok, params, conn}`
  # or `{:error, conn}` with a 4xx response already sent and the conn halted.
  defp fetch_json_body(conn) do
    case read_body_limited(conn, <<>>, @max_body_bytes) do
      {:ok, raw, conn} ->
        case Jason.decode(raw) do
          {:ok, %{} = params} ->
            {:ok, params, conn}

          {:ok, _non_object} ->
            {:error, bad_request(conn, "request body must be a JSON object")}

          {:error, _} ->
            {:error, bad_request(conn, "request body is not valid JSON")}
        end

      {:error, :body_too_large} ->
        {:error,
         conn
         |> send_json(413, %{error: "request body too large"})
         |> Plug.Conn.halt()}

      {:error, _reason} ->
        {:error, bad_request(conn, "could not read request body")}
    end
  end

  defp bad_request(conn, message) do
    conn
    |> send_json(400, %{error: message})
    |> Plug.Conn.halt()
  end

  # Reads the whole request body but gives up once `limit` bytes are buffered.
  defp read_body_limited(conn, acc, limit) when byte_size(acc) <= limit do
    case Plug.Conn.read_body(conn, length: limit + 1 - byte_size(acc)) do
      {:ok, data, conn} ->
        {:ok, acc <> data, conn}

      {:more, data, conn} ->
        read_body_limited(conn, acc <> data, limit)

      {:error, _reason} ->
        {:error, :read_failed}
    end
  end

  defp read_body_limited(_conn, acc, limit) when byte_size(acc) > limit do
    {:error, :body_too_large}
  end

  defp send_json(conn, status, term) do
    conn
    |> Plug.Conn.put_resp_content_type("application/json")
    |> Plug.Conn.send_resp(status, Jason.encode!(term))
  end

  defp internal_error(conn, reason) do
    Logger.error("BooksAPI storage failure: #{inspect(reason)}")
    send_json(conn, 500, %{error: "internal storage error"})
  end
end
