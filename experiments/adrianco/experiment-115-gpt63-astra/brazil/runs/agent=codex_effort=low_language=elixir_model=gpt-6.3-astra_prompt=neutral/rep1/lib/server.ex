defmodule Server do
  def main(args) do
    :io.setopts(:standard_io, encoding: :latin1)
    data = Data.load(List.first(args) || "data/kaggle")

    for line <- IO.binstream(:stdio, :line), result = handle(data, line), result != nil do
      IO.binwrite([JSON.encode!(result), "\n"])
    end
  end

  @str %{type: "string"}
  @bool %{type: "boolean"}
  @page %{
    "limit" => %{type: "integer", minimum: 1, maximum: 500, default: 25},
    "offset" => %{type: "integer", minimum: 0}
  }
  defp choices(xs), do: %{type: "string", enum: xs}

  def tools do
    filters = %{
      "competition" => %{
        type: "string",
        description: "Brasileirão (Serie A), Copa do Brasil, Libertadores, Serie B or Serie C"
      },
      "season" => %{type: "integer"},
      "source" => choices(~w(merged historical league cup extended libertadores)),
      "venue" => choices(~w(home away)),
      "from" => @str,
      "to" => @str,
      "stage" => @str,
      "round" => @str,
      "derby" => @bool
    }

    teams = Map.merge(filters, %{"team" => @str, "opponent" => @str})

    for {name, desc, props} <- [
          {"matches",
           "Find fixtures, results or head-to-head games. Newest first. Inclusive ISO from/to. Stage e.g. final, semifinals, quarterfinals, round of 16, group stage. Derby filters selected Brazilian rivalries. Details includes original CSV fields.",
           Map.merge(
             teams,
             Map.merge(@page, %{"sort" => choices(~w(oldest newest margin)), "details" => @bool})
           )},
          {"standings",
           "Calculated W/D/L, goals and points, default descending points. Specify competition and season for league table. Venue filters performance. Coverage may be partial (2023 Serie A has 377 fixtures). No individual scorers or disciplinary deductions.",
           Map.merge(teams, Map.put(@page, "sort", choices(~w(points goals win_rate))))},
          {"statistics",
           "Goals per game and home win percentage. Supply team for its record and opponent for head-to-head. Group for trends or competitions played.",
           Map.put(teams, "group_by", choices(~w(season competition)))},
          {"players",
           "FIFA snapshot by descending overall. Name and club substring, nationality e.g. Brazil, position code or forward. Details includes skills. include_record joins club results using match filters. Empty means absent from snapshot.",
           Map.merge(
             filters,
             Map.merge(@page, %{
               "name" => @str,
               "club" => @str,
               "nationality" => @str,
               "position" => @str,
               "details" => @bool,
               "include_record" => @bool
             })
           )}
        ],
        do: %{
          name: name,
          description: desc,
          inputSchema: %{type: "object", properties: props, additionalProperties: false}
        }
  end

  def handle(data, line) do
    case JSON.decode(line) do
      {:ok, %{"jsonrpc" => "2.0", "id" => id, "method" => method} = req} when is_binary(method) ->
        case dispatch(data, method, req["params"] || %{}) do
          {:error, c, msg} -> error(id, c, msg)
          result -> %{jsonrpc: "2.0", id: id, result: result}
        end

      {:ok, %{"jsonrpc" => "2.0", "method" => _}} ->
        nil

      {:ok, _} ->
        error(nil, -32600, "Invalid request")

      _ ->
        error(nil, -32700, "Parse error")
    end
  end

  defp error(id, c, msg), do: %{jsonrpc: "2.0", id: id, error: %{code: c, message: msg}}

  defp dispatch(_, "initialize", p) when is_map(p) do
    v = p["protocolVersion"]

    %{
      protocolVersion:
        if(v in ~w(2024-11-05 2025-03-26 2025-06-18 2025-11-25), do: v, else: "2025-06-18"),
      capabilities: %{tools: %{}},
      serverInfo: %{name: "brazil-soccer", version: "1.0.0"}
    }
  end

  defp dispatch(_, "ping", _), do: %{}
  defp dispatch(_, "tools/list", _), do: %{tools: tools()}

  defp dispatch(d, "tools/call", %{"name" => name} = p) do
    args = Map.get(p, "arguments", %{})

    with %{inputSchema: schema} <- Enum.find(tools(), &(&1.name == name)),
         true <- is_map(args) and Enum.all?(args, fn {k, v} -> valid(schema.properties[k], v) end) do
      %{content: [%{type: "text", text: JSON.encode!(Soccer.query(d, name, args))}]}
    else
      _ -> {:error, -32602, "Unknown tool or invalid arguments"}
    end
  end

  defp dispatch(_, m, _) when m in ["initialize", "tools/call"],
    do: {:error, -32602, "Invalid parameters"}

  defp dispatch(_, _, _), do: {:error, -32601, "Method not found"}
  defp valid(%{enum: xs}, v), do: v in xs
  defp valid(%{type: "string"}, v), do: is_binary(v)
  defp valid(%{type: "boolean"}, v), do: is_boolean(v)

  defp valid(%{type: "integer"} = s, v),
    do:
      is_integer(v) and v >= Map.get(s, :minimum, 0) and v <= Map.get(s, :maximum, 1_000_000_000)

  defp valid(_, _), do: false
end
