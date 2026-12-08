# Context: SoccerMcp.CSV — RFC 4180-style CSV parser for the Kaggle datasets.
# Handles quoted fields (with embedded commas and "" escapes), CRLF/LF line
# endings, a leading UTF-8 BOM, and blank lines. Operates on bytes: ASCII
# delimiters never occur inside multi-byte UTF-8 sequences, so UTF-8 text is
# preserved intact.
# Used by: SoccerMcp.Loader. Tests: test/soccer_mcp/csv_test.exs.

defmodule SoccerMcp.CSV do
  @moduledoc "Minimal CSV parser returning rows as lists or header-keyed maps."

  @doc "Parses CSV text into a list of rows, each a list of strings."
  @spec parse(binary()) :: [[binary()]]
  def parse(text) when is_binary(text) do
    text
    |> strip_bom()
    |> scan(<<>>, [], [])
  end

  @doc """
  Parses CSV text whose first row is a header. Returns a list of maps keyed by
  header name. Short rows are padded with empty strings.
  """
  @spec parse_maps(binary()) :: [%{binary() => binary()}]
  def parse_maps(text) do
    case parse(text) do
      [] ->
        []

      [header | rows] ->
        header = Enum.map(header, &String.trim/1)
        width = length(header)

        Enum.map(rows, fn row ->
          padded = Enum.take(row ++ List.duplicate("", width), width)
          header |> Enum.zip(padded) |> Map.new()
        end)
    end
  end

  defp strip_bom(<<0xEF, 0xBB, 0xBF, rest::binary>>), do: rest
  defp strip_bom(text), do: text

  # scan/4: unquoted state. field is a binary accumulator, row is reversed list
  # of finished fields, rows is reversed list of finished rows.
  defp scan(<<>>, field, row, rows), do: finish(field, row, rows)

  defp scan(<<?", rest::binary>>, field, row, rows),
    do: quoted(rest, field, row, rows)

  defp scan(<<?,, rest::binary>>, field, row, rows),
    do: scan(rest, <<>>, [field | row], rows)

  defp scan(<<?\n, rest::binary>>, field, row, rows),
    do: scan(rest, <<>>, [], end_row(field, row, rows))

  defp scan(<<?\r, rest::binary>>, field, row, rows),
    do: scan(rest, field, row, rows)

  defp scan(<<c, rest::binary>>, field, row, rows),
    do: scan(rest, <<field::binary, c>>, row, rows)

  # quoted: inside a "..." section. "" is an escaped quote; a lone " closes it.
  defp quoted(<<>>, field, row, rows), do: finish(field, row, rows)

  defp quoted(<<?", ?", rest::binary>>, field, row, rows),
    do: quoted(rest, <<field::binary, ?">>, row, rows)

  defp quoted(<<?", rest::binary>>, field, row, rows),
    do: scan(rest, field, row, rows)

  defp quoted(<<c, rest::binary>>, field, row, rows),
    do: quoted(rest, <<field::binary, c>>, row, rows)

  defp end_row(field, [], rows) when field == <<>>, do: rows
  defp end_row(field, row, rows), do: [Enum.reverse([field | row]) | rows]

  defp finish(field, row, rows) do
    rows = if field == <<>> and row == [], do: rows, else: [Enum.reverse([field | row]) | rows]
    Enum.reverse(rows)
  end
end
