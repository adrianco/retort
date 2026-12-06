defmodule BookApi.Book do
  @moduledoc """
  Schema, input validation, and serialization for a book.

  Validation rules:

    * `:title`  — required on create; must be a non-blank string.
    * `:author` — required on create; must be a non-blank string.
    * `:year`   — optional; must be an integer (a numeric string is coerced).
    * `:isbn`   — optional; must be a string.

  `cast_create/1` enforces the required fields; `cast_update/1` validates
  only the fields that are actually present, so a PUT body may carry a
  subset of the writable fields.
  """

  @enforce_keys [:title, :author]
  defstruct [:id, :title, :author, :year, :isbn]

  @type t :: %__MODULE__{
          id: integer() | nil,
          title: String.t(),
          author: String.t(),
          year: integer() | nil,
          isbn: String.t() | nil
        }

  @writable_fields [:title, :author, :year, :isbn]
  @required_fields [:title, :author]

  @doc """
  Validates and normalises params for creating a book.

  Returns `{:ok, attrs}` with atom-keyed, validated values, or
  `{:error, errors}` where `errors` maps each offending field (atom key)
  to a message.
  """
  @spec cast_create(map()) :: {:ok, map()} | {:error, %{atom() => String.t()}}
  def cast_create(params), do: cast(params, required?: true)

  @doc """
  Validates and normalises params for updating a book.

  Every field is optional, but a field that *is* present must be valid
  (e.g. a provided title may not be blank). Returns only the fields that
  were present and valid, or `{:error, errors}`.
  """
  @spec cast_update(map()) :: {:ok, map()} | {:error, %{atom() => String.t()}}
  def cast_update(params), do: cast(params, required?: false)

  defp cast(params, required?: required?) when is_map(params) do
    normalized = normalize_keys(params)

    {attrs, errors} =
      Enum.reduce(@writable_fields, {%{}, %{}}, fn field, {attrs, errors} ->
        key = to_string(field)

        cond do
          Map.has_key?(normalized, key) ->
            case validate_field(field, Map.fetch!(normalized, key)) do
              {:ok, value} -> {Map.put(attrs, field, value), errors}
              {:error, message} -> {attrs, Map.put(errors, field, message)}
            end

          required? and field in @required_fields ->
            {attrs, Map.put(errors, field, "is required")}

          true ->
            {attrs, errors}
        end
      end)

    if map_size(errors) == 0, do: {:ok, attrs}, else: {:error, errors}
  end

  defp cast(_other, _opts), do: {:error, %{base: "params must be a map"}}

  # Accepts both string keys (from JSON) and atom keys (from tests/iex).
  defp normalize_keys(params) do
    Map.new(params, fn {key, value} -> {to_string(key), value} end)
  end

  defp validate_field(:title, value), do: validate_nonblank_string(value)
  defp validate_field(:author, value), do: validate_nonblank_string(value)
  defp validate_field(:year, value), do: validate_year(value)
  defp validate_field(:isbn, value), do: validate_optional_string(value)

  defp validate_nonblank_string(value) when is_binary(value) do
    case String.trim(value) do
      "" -> {:error, "must not be blank"}
      trimmed -> {:ok, trimmed}
    end
  end

  defp validate_nonblank_string(_value), do: {:error, "must be a string"}

  defp validate_year(value) when is_integer(value), do: {:ok, value}

  defp validate_year(value) when is_binary(value) do
    case Integer.parse(String.trim(value)) do
      {integer, ""} -> {:ok, integer}
      _other -> {:error, "must be an integer"}
    end
  end

  defp validate_year(_value), do: {:error, "must be an integer"}

  defp validate_optional_string(nil), do: {:ok, nil}
  defp validate_optional_string(value) when is_binary(value), do: {:ok, value}
  defp validate_optional_string(_value), do: {:error, "must be a string"}

  @doc """
  Builds a `%Book{}` from a database row (a map with string keys).
  """
  @spec from_row(map()) :: t()
  def from_row(row) when is_map(row) do
    %__MODULE__{
      id: row["id"],
      title: row["title"],
      author: row["author"],
      year: row["year"],
      isbn: row["isbn"]
    }
  end

  @doc """
  Returns the writable attributes of a book as an atom-keyed map
  (used to merge an update over the current state).
  """
  @spec to_attrs(t()) :: map()
  def to_attrs(%__MODULE__{} = book) do
    %{title: book.title, author: book.author, year: book.year, isbn: book.isbn}
  end

  @doc """
  Serialises a book to a map with string keys, ready for JSON encoding.
  """
  @spec to_map(t()) :: map()
  def to_map(%__MODULE__{} = book) do
    %{
      "id" => book.id,
      "title" => book.title,
      "author" => book.author,
      "year" => book.year,
      "isbn" => book.isbn
    }
  end
end