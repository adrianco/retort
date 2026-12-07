defmodule BooksAPI.Router do
  @moduledoc """
  HTTP interface for the book collection API.

  Endpoints:

    * `GET    /health`     - health check
    * `GET    /books`      - list books (optional `?author=` filter)
    * `POST   /books`      - create a book
    * `GET    /books/:id`  - fetch one book
    * `PUT    /books/:id`  - update a book
    * `DELETE /books/:id`  - delete a book
  """
  use Plug.Router

  require Logger

  alias BooksAPI.Books

  # Plug.Test connections carry unfetched query params; this is a no-op on
  # real servers and parses the query string on test connections.
  plug :ensure_query_params
  plug :match
  plug :dispatch

  defp ensure_query_params(conn, _opts) do
    fetch_query_params(conn)
  end

  get "/health" do
    send_json(conn, 200, %{"status" => "ok"})
  end

  get "/books" do
    case Books.list_books(author: conn.query_params["author"]) do
      {:ok, books} ->
        send_json(conn, 200, books)

      {:error, reason} ->
        send_internal_error(conn, reason)
    end
  end

  post "/books" do
    with {:ok, attrs} <- read_json_object(conn),
         {:ok, book} <- Books.create_book(attrs) do
      send_json(conn, 201, book)
    else
      {:error, :invalid_json} ->
        send_json(conn, 400, %{"error" => "request body must be a valid JSON object"})

      {:error, :body_too_large} ->
        send_json(conn, 413, %{"error" => "request body too large"})

      {:error, {:invalid, message}} ->
        send_json(conn, 400, %{"error" => message})

      other ->
        send_internal_error(conn, other)
    end
  end

  get "/books/:id" do
    with {:ok, book_id} <- fetch_id(id),
         {:ok, book} <- Books.get_book(book_id) do
      send_json(conn, 200, book)
    else
      {:error, :invalid_id} ->
        send_json(conn, 400, %{"error" => "book id must be an integer"})

      {:error, :not_found} ->
        send_not_found(conn)

      other ->
        send_internal_error(conn, other)
    end
  end

  put "/books/:id" do
    with {:ok, book_id} <- fetch_id(id),
         {:ok, attrs} <- read_json_object(conn),
         {:ok, book} <- Books.update_book(book_id, attrs) do
      send_json(conn, 200, book)
    else
      {:error, :invalid_id} ->
        send_json(conn, 400, %{"error" => "book id must be an integer"})

      {:error, :invalid_json} ->
        send_json(conn, 400, %{"error" => "request body must be a valid JSON object"})

      {:error, :body_too_large} ->
        send_json(conn, 413, %{"error" => "request body too large"})

      {:error, :not_found} ->
        send_not_found(conn)

      {:error, {:invalid, message}} ->
        send_json(conn, 400, %{"error" => message})

      other ->
        send_internal_error(conn, other)
    end
  end

  delete "/books/:id" do
    with {:ok, book_id} <- fetch_id(id),
         {:ok, _book} <- Books.delete_book(book_id) do
      send_resp(conn, 204, "")
    else
      {:error, :invalid_id} ->
        send_json(conn, 400, %{"error" => "book id must be an integer"})

      {:error, :not_found} ->
        send_not_found(conn)

      other ->
        send_internal_error(conn, other)
    end
  end

  # Catch-all so unmatched requests still get a JSON body.
  match _ do
    send_json(conn, 404, %{"error" => "not found"})
  end

  ## Helpers

  defp fetch_id(raw) do
    case Integer.parse(raw) do
      {id, ""} when id > 0 -> {:ok, id}
      _other -> {:error, :invalid_id}
    end
  end

  defp read_json_object(conn) do
    case Plug.Conn.read_body(conn, length: 16_000_000) do
      {:ok, body, _conn} -> decode_json_body(body)
      {:more, _partial, _conn} -> {:error, :body_too_large}
      {:error, _reason} -> {:error, :invalid_json}
    end
  end

  defp decode_json_body(body) do
    case Jason.decode(body) do
      {:ok, %{} = map} -> {:ok, map}
      _other -> {:error, :invalid_json}
    end
  end

  defp send_json(conn, status, term) do
    conn
    |> put_resp_content_type("application/json")
    |> send_resp(status, Jason.encode!(term))
  end

  defp send_not_found(conn) do
    send_json(conn, 404, %{"error" => "book not found"})
  end

  defp send_internal_error(conn, reason) do
    Logger.error("BooksAPI.Router unhandled error: #{inspect(reason)}")
    send_json(conn, 500, %{"error" => "internal server error"})
  end
end