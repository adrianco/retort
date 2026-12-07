defmodule BookApi.Router do
  @moduledoc "HTTP interface for the book collection. All responses are JSON."
  use Plug.Router

  alias BookApi.Books

  plug(:match)
  plug(:dispatch)

  get "/health" do
    json(conn, 200, %{status: "ok"})
  end

  get "/books" do
    conn = fetch_query_params(conn)
    books = Books.list_books(author: conn.query_params["author"])
    json(conn, 200, books)
  end

  post "/books" do
    with {:ok, attrs} <- read_json(conn),
         {:ok, book} <- Books.create_book(attrs) do
      json(conn, 201, book)
    else
      error -> render_error(conn, error)
    end
  end

  get "/books/:id" do
    case Books.get_book(id) do
      {:ok, book} -> json(conn, 200, book)
      error -> render_error(conn, error)
    end
  end

  put "/books/:id" do
    with {:ok, attrs} <- read_json(conn),
         {:ok, book} <- Books.update_book(id, attrs) do
      json(conn, 200, book)
    else
      error -> render_error(conn, error)
    end
  end

  delete "/books/:id" do
    case Books.delete_book(id) do
      {:ok, _book} -> send_resp(conn, 204, "")
      error -> render_error(conn, error)
    end
  end

  match _ do
    json(conn, 404, %{error: "not found"})
  end

  defp read_json(conn) do
    with {:ok, body, _conn} <- Plug.Conn.read_body(conn),
         {:ok, %{} = attrs} <- Jason.decode(body) do
      {:ok, attrs}
    else
      _ -> {:error, :invalid_json}
    end
  end

  defp render_error(conn, {:error, :invalid_json}),
    do: json(conn, 400, %{error: "request body must be a JSON object"})

  defp render_error(conn, {:error, :not_found}),
    do: json(conn, 404, %{error: "book not found"})

  defp render_error(conn, {:error, %Ecto.Changeset{} = changeset}) do
    status = if unique_violation?(changeset), do: 409, else: 422
    json(conn, status, %{errors: format_errors(changeset)})
  end

  defp unique_violation?(changeset) do
    Enum.any?(changeset.errors, fn {_field, {_msg, opts}} ->
      Keyword.get(opts, :constraint) == :unique
    end)
  end

  defp format_errors(changeset) do
    Ecto.Changeset.traverse_errors(changeset, fn {msg, opts} ->
      Regex.replace(~r"%{(\w+)}", msg, fn _, key ->
        opts |> Keyword.get(String.to_existing_atom(key), key) |> to_string()
      end)
    end)
  end

  defp json(conn, status, body) do
    conn
    |> put_resp_content_type("application/json")
    |> send_resp(status, Jason.encode!(body))
  end
end
