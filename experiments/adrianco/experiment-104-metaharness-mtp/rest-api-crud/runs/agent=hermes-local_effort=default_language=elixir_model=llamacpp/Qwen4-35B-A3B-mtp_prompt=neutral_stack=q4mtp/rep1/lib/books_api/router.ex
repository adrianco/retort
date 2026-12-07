defmodule BooksAPI.Router do
  @moduledoc """
  HTTP interface for the book collection API: a `Plug.Router` served by
  Bandit. All responses are JSON; errors use `{"error": message}`.
  """

  use Plug.Router

  alias BooksAPI.Books

  plug :match
  plug :dispatch

  get "/health" do
    send_json(conn, 200, %{status: "ok"})
  end

  get "/books" do
    conn = Plug.Conn.fetch_query_params(conn)

    books =
      case conn.query_params do
        %{"author" => author} when is_binary(author) -> Books.list_books_by_author(author)
        _other -> Books.list_books()
      end

    send_json(conn, 200, books)
  end

  post "/books" do
    with {:ok, params} <- json_params(conn) do
      case Books.create_book(params) do
        {:ok, book} -> send_json(conn, 201, book)
        {:error, message} -> send_json(conn, 400, %{error: message})
      end
    else
      {:error, :invalid_body} -> send_json(conn, 400, %{error: "invalid JSON body"})
    end
  end

  get "/books/:id" do
    case parse_id(id) do
      {:ok, book_id} ->
        case Books.get_book(book_id) do
          {:ok, book} -> send_json(conn, 200, book)
          :error -> send_json(conn, 404, %{error: "book not found"})
        end

      :error ->
        send_json(conn, 404, %{error: "book not found"})
    end
  end

  put "/books/:id" do
    with {:ok, book_id} <- parse_id(id),
         {:ok, params} <- json_params(conn) do
      case Books.update_book(book_id, params) do
        {:ok, book} -> send_json(conn, 200, book)
        {:error, :not_found} -> send_json(conn, 404, %{error: "book not found"})
        {:error, message} -> send_json(conn, 400, %{error: message})
      end
    else
      :error -> send_json(conn, 404, %{error: "book not found"})
      {:error, :invalid_body} -> send_json(conn, 400, %{error: "invalid JSON body"})
    end
  end

  delete "/books/:id" do
    case parse_id(id) do
      {:ok, book_id} ->
        case Books.delete_book(book_id) do
          :ok -> Plug.Conn.send_resp(conn, 204, "")
          :not_found -> send_json(conn, 404, %{error: "book not found"})
        end

      :error ->
        send_json(conn, 404, %{error: "book not found"})
    end
  end

  match _ do
    send_json(conn, 404, %{error: "not found"})
  end

  # --- Helpers ---

  defp send_json(conn, status, term) do
    conn
    |> Plug.Conn.put_resp_content_type("application/json")
    |> Plug.Conn.send_resp(status, Jason.encode!(term))
  end

  defp parse_id(id) do
    case Integer.parse(id) do
      {n, ""} when n > 0 -> {:ok, n}
      _other -> :error
    end
  end

  # Read and decode a JSON object request body.
  defp json_params(conn) do
    case Plug.Conn.read_body(conn, length: 10_000_000) do
      {:ok, body, _conn} ->
        case Jason.decode(body) do
          {:ok, %{} = params} -> {:ok, params}
          _other -> {:error, :invalid_body}
        end

      _other ->
        {:error, :invalid_body}
    end
  end
end