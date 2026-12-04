defmodule BookApi.Router do
  @moduledoc """
  HTTP interface for the book collection. All bodies are JSON.

  Status codes: 200 OK, 201 Created, 204 No Content, 400 malformed JSON,
  404 unknown route or book, 422 validation failure, 503 database unavailable.
  """
  use Plug.Router

  alias BookApi.{Book, Store}

  plug(:match)
  plug(:dispatch)

  get "/health" do
    case Store.ping() do
      :ok -> send_json(conn, 200, %{status: "ok"})
      _ -> send_json(conn, 503, %{status: "unavailable"})
    end
  end

  get "/books" do
    conn = fetch_query_params(conn)

    filters =
      if Map.has_key?(conn.query_params, "author"),
        do: [author: conn.query_params["author"]],
        else: []

    {:ok, books} = Store.list(filters)
    send_json(conn, 200, books)
  end

  post "/books" do
    with {:ok, params} <- read_json(conn),
         {:ok, book} <- Book.build(params),
         {:ok, saved} <- Store.create(book) do
      conn
      |> put_resp_header("location", "/books/#{saved.id}")
      |> send_json(201, saved)
    else
      {:error, :invalid_json} ->
        send_json(conn, 400, %{error: "request body must be a JSON object"})

      {:error, errors} ->
        send_json(conn, 422, %{errors: errors})
    end
  end

  get "/books/:id" do
    with {:ok, id} <- parse_id(id),
         {:ok, book} <- Store.get(id) do
      send_json(conn, 200, book)
    else
      _ -> not_found(conn)
    end
  end

  put "/books/:id" do
    with {:ok, id} <- parse_id(id),
         {:ok, params} <- read_json(conn),
         {:ok, book} <- Store.update(id, &Book.apply_params(&1, params)) do
      send_json(conn, 200, book)
    else
      {:error, :invalid_json} ->
        send_json(conn, 400, %{error: "request body must be a JSON object"})

      {:error, :not_found} ->
        not_found(conn)

      {:error, errors} when is_map(errors) ->
        send_json(conn, 422, %{errors: errors})

      :error ->
        not_found(conn)
    end
  end

  delete "/books/:id" do
    with {:ok, id} <- parse_id(id),
         :ok <- Store.delete(id) do
      send_resp(conn, 204, "")
    else
      _ -> not_found(conn)
    end
  end

  match _ do
    not_found(conn)
  end

  defp parse_id(raw) do
    case Integer.parse(raw) do
      {id, ""} when id > 0 -> {:ok, id}
      _ -> :error
    end
  end

  defp read_json(conn) do
    with {:ok, body, _conn} <- read_body(conn),
         {:ok, %{} = params} <- Jason.decode(body) do
      {:ok, params}
    else
      _ -> {:error, :invalid_json}
    end
  end

  defp not_found(conn), do: send_json(conn, 404, %{error: "not found"})

  defp send_json(conn, status, body) do
    conn
    |> put_resp_content_type("application/json")
    |> send_resp(status, Jason.encode!(body))
  end
end
