defmodule BookApi.Router do
  @moduledoc """
  HTTP interface for the book collection.

  Every response is JSON (`application/json`). Errors come as either:

      {"error": "book not found"}             # request-level error
      {"errors": {"title": "is required"}}    # per-field validation errors

  ## Endpoints

    * `GET    /health`    — health check (also pings the database)
    * `POST   /books`     — create a book; 201 + `Location` header
    * `GET    /books`     — list books; optional `?author=` substring filter
    * `GET    /books/:id` — fetch one book
    * `PUT    /books/:id` — update a book (partial updates supported)
    * `DELETE /books/:id` — delete a book; 204 on success

  Anything else answers `404` with a JSON body.
  """

  use Plug.Router

  alias BookApi.{Book, Store}
  alias Plug.Conn

  # Refuse absurdly large bodies early.
  @max_body_bytes 8_000_000

  # Read the (optional) request body for every request so the actions can
  # parse it; runs before routing.
  plug(:read_request_body)

  # HEAD requests behave like GET without a body.
  plug(Plug.Head)

  plug(:match)
  plug(:dispatch)

  ## Routes

  get "/health" do
    case Store.ping() do
      :ok ->
        json(conn, 200, %{status: "ok"})

      {:error, reason} ->
        json(conn, 503, %{status: "unavailable", detail: inspect(reason)})
    end
  end

  get "/books" do
    conn = Conn.fetch_query_params(conn)

    case Store.list_books(conn.query_params["author"]) do
      {:ok, books} ->
        json(conn, 200, Enum.map(books, &book_to_json/1))

      {:error, reason} ->
        json(conn, 500, %{error: "failed to list books", detail: inspect(reason)})
    end
  end

  post "/books" do
    with {:ok, attrs} <- parse_body(conn),
         {:ok, params} <- Book.validate(attrs, :create) do
      case Store.create_book(params) do
        {:ok, book} ->
          conn
          |> Conn.put_resp_header("location", "/books/#{book.id}")
          |> json(201, book_to_json(book))

        {:error, reason} ->
          json(conn, 500, %{error: "failed to create book", detail: inspect(reason)})
      end
    else
      {:error, :invalid_json} ->
        json(conn, 400, %{error: "request body is not valid JSON"})

      {:error, :not_an_object} ->
        json(conn, 400, %{error: "request body must be a JSON object"})

      {:error, errors} when is_map(errors) ->
        json(conn, 400, %{errors: errors})
    end
  end

  get "/books/:id" do
    with {:ok, id} <- parse_id(id) do
      case Store.get_book(id) do
        {:ok, book} ->
          json(conn, 200, book_to_json(book))

        {:error, :not_found} ->
          json(conn, 404, %{error: "book not found"})

        {:error, reason} ->
          json(conn, 500, %{error: "failed to fetch book", detail: inspect(reason)})
      end
    else
      :error ->
        json(conn, 400, %{error: "book id must be an integer"})
    end
  end

  put "/books/:id" do
    with {:ok, id} <- parse_id(id),
         {:ok, attrs} <- parse_body(conn),
         {:ok, params} <- Book.validate(attrs, :update) do
      case Store.update_book(id, params) do
        {:ok, book} ->
          json(conn, 200, book_to_json(book))

        {:error, :not_found} ->
          json(conn, 404, %{error: "book not found"})

        {:error, reason} ->
          json(conn, 500, %{error: "failed to update book", detail: inspect(reason)})
      end
    else
      :error ->
        json(conn, 400, %{error: "book id must be an integer"})

      {:error, :invalid_json} ->
        json(conn, 400, %{error: "request body is not valid JSON"})

      {:error, :not_an_object} ->
        json(conn, 400, %{error: "request body must be a JSON object"})

      {:error, errors} when is_map(errors) ->
        json(conn, 400, %{errors: errors})
    end
  end

  delete "/books/:id" do
    with {:ok, id} <- parse_id(id) do
      case Store.delete_book(id) do
        :ok ->
          Conn.send_resp(conn, 204, "")

        {:error, :not_found} ->
          json(conn, 404, %{error: "book not found"})

        {:error, reason} ->
          json(conn, 500, %{error: "failed to delete book", detail: inspect(reason)})
      end
    else
      :error ->
        json(conn, 400, %{error: "book id must be an integer"})
    end
  end

  # Catch-all so unmatched routes also get a JSON body.
  match _ do
    json(conn, 404, %{error: "not found"})
  end

  ## Helpers

  # Sends a JSON response.
  defp json(conn, status, term) do
    conn
    |> Conn.put_resp_content_type("application/json")
    |> Conn.send_resp(status, Jason.encode!(term))
  end

  # Decodes the request body (read earlier by the :read_request_body plug)
  # and requires it to be a JSON object.
  defp parse_body(conn) do
    raw = conn.assigns[:raw_body] || ""

    case Jason.decode(raw) do
      {:ok, %{} = attrs} -> {:ok, attrs}
      {:ok, _other} -> {:error, :not_an_object}
      {:error, _} -> {:error, :invalid_json}
    end
  end

  # Path ids must be positive integers.
  defp parse_id(id) do
    case Integer.parse(id) do
      {n, ""} when n > 0 -> {:ok, n}
      _other -> :error
    end
  end

  defp book_to_json(%Book{} = book) do
    %{
      "id" => book.id,
      "title" => book.title,
      "author" => book.author,
      "year" => book.year,
      "isbn" => book.isbn,
      "inserted_at" => book.inserted_at,
      "updated_at" => book.updated_at
    }
  end

  ## Plug callbacks

  defp read_request_body(conn, _opts) do
    case Conn.read_body(conn, length: @max_body_bytes) do
      {:ok, body, conn} ->
        Conn.assign(conn, :raw_body, body)

      {:error, :length} ->
        conn
        |> json(413, %{error: "request body is too large"})
        |> Conn.halt()

      {:error, _reason} ->
        conn
        |> json(400, %{error: "could not read request body"})
        |> Conn.halt()
    end
  end
end
