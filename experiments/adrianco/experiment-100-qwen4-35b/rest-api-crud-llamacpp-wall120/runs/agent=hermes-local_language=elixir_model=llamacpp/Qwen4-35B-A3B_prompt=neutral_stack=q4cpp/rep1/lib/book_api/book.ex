defmodule BookApi.Book do
  @moduledoc """
  The book schema, plus request validation and casting.

  ## Validation rules

    * `title` and `author` are **required**, must be strings, and are trimmed
      of surrounding whitespace.
    * `year` is optional; when present it must be an integer (a string of
      digits, e.g. `"1922"`, is coerced to one). `null` is allowed.
    * `isbn` is optional; when present it must be a string; blank strings and
      `null` normalise to `nil`.
    * Unknown fields are ignored.

  `validate/2` collects *all* field errors at once instead of stopping at the
  first one, so API clients get a complete picture of what is wrong.
  """

  defstruct [:id, :title, :author, :year, :isbn, :inserted_at, :updated_at]

  @type t :: %__MODULE__{
          id: pos_integer() | nil,
          title: String.t() | nil,
          author: String.t() | nil,
          year: integer() | nil,
          isbn: String.t() | nil,
          inserted_at: String.t() | nil,
          updated_at: String.t() | nil
        }

  @fields ~w(title author year isbn)a
  @required_fields ~w(title author)a

  @doc """
  Validates and casts raw request attributes (string or atom keys).

  ## Modes

    * `:create` — `title` and `author` are required. The returned params map
      always contains all four fields (optional ones default to `nil`).
    * `:update` — every field is optional; the returned params map contains
      only the fields that were present (and valid).

  Returns `{:ok, params}` or `{:error, errors}` where `errors` maps field
  names (as strings) to human-readable messages.
  """
  @spec validate(map(), :create | :update) :: {:ok, map()} | {:error, map()}
  def validate(attrs, mode \\ :create)

  def validate(attrs, mode) when mode in [:create, :update] do
    {params, errors} =
      Enum.reduce(@fields, {initial_params(mode), %{}}, fn field, {params, errors} ->
        case fetch_field(attrs, field) do
          :missing ->
            if mode == :create and field in @required_fields do
              {params, Map.put(errors, to_string(field), "is required")}
            else
              {params, errors}
            end

          {:value, value} ->
            case validate_value(field, value) do
              {:ok, cast_value} ->
                {Map.put(params, field, cast_value), errors}

              {:error, message} ->
                {params, Map.put(errors, to_string(field), message)}
            end
        end
      end)

    if map_size(errors) == 0 do
      {:ok, params}
    else
      {:error, errors}
    end
  end

  # For :create the params always carry all four fields; for :update only the
  # fields the client actually sent.
  defp initial_params(:create), do: %{year: nil, isbn: nil}
  defp initial_params(:update), do: %{}

  # JSON gives us string keys; internal callers may use atoms. Accept both.
  defp fetch_field(attrs, field) do
    case Map.fetch(attrs, to_string(field)) do
      {:ok, value} ->
        {:value, value}

      :error ->
        case Map.fetch(attrs, field) do
          {:ok, value} -> {:value, value}
          :error -> :missing
        end
    end
  end

  defp validate_value(:title, value), do: validate_text(value)
  defp validate_value(:author, value), do: validate_text(value)
  defp validate_value(:year, value), do: validate_year(value)
  defp validate_value(:isbn, value), do: validate_isbn(value)

  defp validate_text(value) do
    cond do
      is_nil(value) ->
        {:error, "is required"}

      not is_binary(value) ->
        {:error, "must be a string"}

      true ->
        case String.trim(value) do
          "" -> {:error, "cannot be blank"}
          trimmed -> {:ok, trimmed}
        end
    end
  end

  defp validate_year(value) do
    cond do
      is_integer(value) ->
        {:ok, value}

      is_nil(value) ->
        {:ok, nil}

      is_binary(value) ->
        case Integer.parse(value) do
          {year, ""} -> {:ok, year}
          _other -> {:error, "must be an integer"}
        end

      true ->
        {:error, "must be an integer"}
    end
  end

  defp validate_isbn(value) do
    cond do
      is_nil(value) ->
        {:ok, nil}

      is_binary(value) ->
        case String.trim(value) do
          "" -> {:ok, nil}
          trimmed -> {:ok, trimmed}
        end

      true ->
        {:error, "must be a string"}
    end
  end
end
