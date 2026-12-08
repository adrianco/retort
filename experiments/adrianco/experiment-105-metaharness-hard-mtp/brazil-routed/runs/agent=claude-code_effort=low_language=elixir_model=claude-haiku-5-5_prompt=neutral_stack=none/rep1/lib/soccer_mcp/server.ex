# Context: SoccerMcp.Server — MCP server over stdio using newline-delimited
# JSON-RPC 2.0 (the MCP stdio transport). Supports initialize, ping,
# tools/list and tools/call; notifications get no response. handle/2 is a pure
# function over one decoded message and is what the tests exercise; run/2 is
# the blocking stdio loop used by `mix soccer_mcp.serve`.
# Used by: Mix.Tasks.SoccerMcp.Serve. Tests: test/soccer_mcp/server_test.exs.

defmodule SoccerMcp.Server do
  @moduledoc "JSON-RPC 2.0 / MCP stdio server."

  alias SoccerMcp.{Store, Tools}

  @protocol_version "2024-11-05"

  @doc "Reads newline-delimited JSON-RPC requests from `input` and writes responses to `output`."
  def run(input \\ :stdio, output \\ :stdio, data_server \\ Store) do
    case IO.binread(input, :line) do
      :eof ->
        :ok

      {:error, _} ->
        :ok

      line when is_binary(line) ->
        case String.trim(line) do
          "" -> :ok
          json -> maybe_write(output, process(json, data_server))
        end

        run(input, output, data_server)
    end
  end

  @doc "Handles one raw JSON line. Returns the encoded response, or nil for notifications."
  def process(json, data_server \\ Store) do
    response =
      case Jason.decode(json) do
        {:ok, msg} when is_map(msg) -> handle(msg, data_server)
        {:ok, _} -> error(nil, -32600, "Invalid Request")
        {:error, _} -> error(nil, -32700, "Parse error")
      end

    response && Jason.encode!(response)
  end

  @doc "Handles one decoded JSON-RPC message. Returns a response map or nil."
  def handle(%{"method" => "initialize", "id" => id}, _data_server) do
    result(id, %{
      protocolVersion: @protocol_version,
      capabilities: %{tools: %{}},
      serverInfo: %{name: "brazilian-soccer-mcp", version: "0.1.0"}
    })
  end

  def handle(%{"method" => "notifications/" <> _}, _data_server), do: nil

  def handle(%{"method" => "ping", "id" => id}, _data_server), do: result(id, %{})

  def handle(%{"method" => "tools/list", "id" => id}, _data_server),
    do: result(id, %{tools: Tools.definitions()})

  def handle(
        %{"method" => "tools/call", "id" => id, "params" => %{"name" => name} = params},
        data_server
      ) do
    args = Map.get(params, "arguments") || %{}
    data = Store.data(data_server)

    case Tools.call(name, args, data) do
      {:ok, text} -> result(id, content(text, false))
      {:error, text} -> result(id, content(text, true))
    end
  end

  def handle(%{"method" => "tools/call", "id" => id}, _data_server),
    do: error(id, -32602, "Invalid params: name is required")

  def handle(%{"id" => id, "method" => method}, _data_server),
    do: error(id, -32601, "Method not found: #{method}")

  def handle(_msg, _data_server), do: nil

  defp content(text, is_error), do: %{content: [%{type: "text", text: text}], isError: is_error}

  defp result(id, result), do: %{jsonrpc: "2.0", id: id, result: result}

  defp error(id, code, message),
    do: %{jsonrpc: "2.0", id: id, error: %{code: code, message: message}}

  defp maybe_write(_output, nil), do: :ok
  defp maybe_write(output, json), do: IO.binwrite(output, json <> "\n")
end
