defmodule BookApi.Router do
  @moduledoc """
  HTTP interface for the book collection API.

  Routes:
    * `GET    /health`    — liveness probe
    * `GET    /books`     — list books (optional `?author=` filter)
    * `POST   /books`     — create a book
    * `GET    /books/:id` — fetch one book
    * `PUT    /books/:id` — update a book
    * `DELETE /books/:id` — delete a book
  """

  use Plug.Router

  alias BookApi.Books

  plug :match
  plug :dispatch

  # --- Routes -------------------------------------------------------------------

  get "/health" do
    send_json(conn, 200, %{status: "ok"})
  end

  get "/books" do
    result =
      case conn.query_params["author"] do
        author when is_binary(author) and author != "" -> Books.list_by_author(author)
        _ -> Books.list()
      end

    respond(conn, 200, result)
  end

  post "/books" do
    with {:ok, attrs} <- read_attrs(conn) do
      respond(conn, 201, Books.create(attrs))
    else
      {:error, reason} -> send_error(conn, reason)
    end
  end

  get "/books/:id" do
    with {:ok, id} <- fetch_id(conn) do
      respond(conn, 200, Books.get(id))
    else
      {:error, reason} -> send_error(conn, reason)
    end
  end

  put "/books/:id" do
    with {:ok, id} <- fetch_id(conn),
         {:ok, attrs} <- read_attrs(conn) do
      respond(conn, 200, Books.update(id, attrs))
    else
      {:error, reason} -> send_error(conn, reason)
    end
  end

  delete "/books/:id" do
    with {:ok, id} <- fetch_id(conn) do
      respond(conn, 200, Books.delete(id))
    else
      {:error, reason} -> send_error(conn, reason)
    end
  end

  match _ do
    send_json(conn, 404, %{error: "not found"})
  end

  # --- Helpers --------------------------------------------------------------------

  defp fetch_id(conn) do
    case conn.params["id"] do
      id -> parse_id(id)
    end
  end

  defp parse_id(id) when is_binary(id) do
    case Integer.parse(id) do
      {int, ""} -> {:ok, int}
      _ -> {:error, :invalid_id}
    end
  end

  defp parse_id(_), do: {:error, :invalid_id}

  defp read_attrs(conn) do
    case Plug.Conn.read_body(conn, length: 1_000_000) do
      {:ok, body, _conn} ->
        case Jason.decode(body) do
          {:ok, %{} = attrs} -> {:ok, attrs}
          {:error, _} -> {:error, :invalid_json}
        end

      {:error, reason} ->
        {:error, reason}
    end
  end

  defp respond(conn, status, {:ok, data}) do
    send_json(conn, status, data)
  end

  defp respond(conn, _status, {:error, reason}) do
    send_error(conn, reason)
  end

  defp send_error(conn, reason) do
    {status, message} = error_status_and_message(reason)
    send_json(conn, status, %{error: message})
  end

  defp send_json(conn, status, term) do
    conn
    |> Plug.Conn.put_resp_content_type("application/json")
    |> Plug.Conn.send_resp(status, Jason.encode!(term))
  end

  defp error_status_and_message(:not_found), do: {404, "not found"}
  defp error_status_and_message(:invalid_id), do: {400, "invalid id"}
  defp error_status_and_message(:invalid_json), do: {400, "invalid JSON"}

  defp error_status_and_message({:missing_field, field}),
    do: {400, "missing required field: #{field}"}

  defp error_status_and_message(_), do: {500, "internal server error"}
end