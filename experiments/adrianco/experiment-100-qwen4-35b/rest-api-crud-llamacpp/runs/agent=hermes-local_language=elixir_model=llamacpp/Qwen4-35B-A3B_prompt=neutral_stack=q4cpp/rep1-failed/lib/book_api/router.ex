defmodule BookApi.Router do
  @moduledoc """
  HTTP interface for the book collection API.

  Routes:

    * `GET    /health`    — liveness probe
    * `GET    /books`     — list books (optional `?author=` substring filter)
    * `POST   /books`     — create a book
    * `GET    /books/:id` — fetch one book
    * `PUT    /books/:id` — update a book
    * `DELETE /books/:id` — delete a book

  All responses are JSON. Success payloads are the bare resource (or
  array of resources); errors use `%{"error" => message}` or, for field
  validation, `%{"errors" => %{field => message}}`.
  """

  use Plug.Router

  alias BookApi.{Book, Books}

  # Maximum accepted request body size (8 MiB) — a guard against unbounded reads.
  @max_body_bytes 8_000_000

  plug(:match)
  plug(:dispatch)

  get "/health" do
    send_json(conn, 200, %{status: "ok"})
  end

  get "/books" do
    conn = Plug.Conn.fetch_query_params(conn)

    case Books.list(author: conn.query_params["author"]) do
      {:ok, books} ->
        send_json(conn, 200, Enum.map(books, &Book.to_map/1))

      {:error, reason} ->
        send_json(conn, 500, %{error: "failed to list books: #{inspect(reason)}"})
    end
  end

  post "/books" do
    with {:ok, params} <- read_json_params(conn),
         {:ok, book} <- Books.create(params) do
      conn
      |> Plug.Conn.put_resp_header("location", "/books/#{book.id}")
      |> send_json(201, Book.to_map(book))
    else
      {:error, :invalid_json} ->
        send_json(conn, 400, %{error: "request body must be a valid JSON object"})

      {:error, :validation, errors} ->
        send_json(conn, 422, %{errors: format_errors(errors)})

      {:error, reason} ->
        send_json(conn, 500, %{error: "failed to create book: #{inspect(reason)}"})
    end
  end

  get "/books/:id" do
    with {:ok, id} <- fetch_id(conn),
         {:ok, book} <- Books.get(id) do
      send_json(conn, 200, Book.to_map(book))
    else
      {:error, :invalid_id} ->
        send_json(conn, 400, %{error: "book id must be an integer"})

      {:error, :not_found} ->
        send_json(conn, 404, %{error: "book not found"})

      {:error, reason} ->
        send_json(conn, 500, %{error: "failed to fetch book: #{inspect(reason)}"})
    end
  end

  put "/books/:id" do
    with {:ok, id} <- fetch_id(conn),
         {:ok, params} <- read_json_params(conn),
         {:ok, book} <- Books.update(id, params) do
      send_json(conn, 200, Book.to_map(book))
    else
      {:error, :invalid_id} ->
        send_json(conn, 400, %{error: "book id must be an integer"})

      {:error, :invalid_json} ->
        send_json(conn, 400, %{error: "request body must be a valid JSON object"})

      {:error, :validation, errors} ->
        send_json(conn, 422, %{errors: format_errors(errors)})

      {:error, :not_found} ->
        send_json(conn, 404, %{error: "book not found"})

      {:error, reason} ->
        send_json(conn, 500, %{error: "failed to update book: #{inspect(reason)}"})
    end
  end

  delete "/books/:id" do
    with {:ok, id} <- fetch_id(conn),
         :ok <- Books.delete(id) do
      Plug.Conn.send_resp(conn, 204, "")
    else
      {:error, :invalid_id} ->
        send_json(conn, 400, %{error: "book id must be an integer"})

      {:error, :not_found} ->
        send_json(conn, 404, %{error: "book not found"})

      {:error, reason} ->
        send_json(conn, 500, %{error: "failed to delete book: #{inspect(reason)}"})
    end
  end

  # Catch-all: anything unmatched is a JSON 404 rather than Plug's default.
  match _ do
    send_json(conn, 404, %{error: "not found"})
  end

  ## Helpers

  defp send_json(conn, status, term) do
    conn
    |> Plug.Conn.put_resp_content_type("application/json")
    |> Plug.Conn.send_resp(status, Jason.encode!(term))
  end

  # Reads and decodes the request body, requiring a JSON object.
  defp read_json_params(conn) do
    case Plug.Conn.read_body(conn, length: @max_body_bytes) do
      {:ok, body, _conn} ->
        case Jason.decode(body) do
          {:ok, %{} = params} -> {:ok, params}
          _other -> {:error, :invalid_json}
        end

      {:more, _partial, _conn} ->
        {:error, :invalid_json}

      {:error, _reason} ->
        {:error, :invalid_json}
    end
  end

  # Extracts and validates the :id path parameter.
  defp fetch_id(conn) do
    case conn.params["id"] do
      id when is_binary(id) ->
        case Integer.parse(id) do
          {integer, ""} -> {:ok, integer}
          _other -> {:error, :invalid_id}
        end

      _other ->
        {:error, :invalid_id}
    end
  end

  # Validation errors use atom keys internally; surface them as strings.
  defp format_errors(errors) when is_map(errors) do
    Map.new(errors, fn {field, message} -> {to_string(field), message} end)
  end
end