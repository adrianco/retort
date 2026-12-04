defmodule Soccer.MCP do
  @moduledoc "Model Context Protocol server using newline-delimited JSON-RPC over stdio."

  alias Soccer.{Data, Query}

  @versions ~w(2025-11-25 2025-06-18 2025-03-26 2024-11-05)
  @server %{name: "brazilian-soccer", version: "1.0.0"}
  @sources ~w(Brasileirao_Matches.csv Brazilian_Cup_Matches.csv Libertadores_Matches.csv
    novo_campeonato_brasileiro.csv BR-Football-Dataset.csv)

  @filters %{
    "team" => {"Club name, including common aliases or state suffixes", :string},
    "opponent" => {"Second club for head-to-head filtering. Requires team", :string},
    "venue" => {"Side played by the selected team", {:enum, ~w(home away either)}},
    "season" => {"Competition season year", {:integer, 1, 9999}},
    "competition" =>
      {"Competition name, such as Série A, Copa do Brasil or Libertadores", :string},
    "date_from" => {"Inclusive start date in YYYY-MM-DD or DD/MM/YYYY", :date},
    "date_to" => {"Inclusive end date in YYYY-MM-DD or DD/MM/YYYY", :date},
    "round" => {"Round number from the source", {:integer, 1, 100}},
    "stage" =>
      {"Stage such as final, semifinals, quarterfinals, round of 16 or group stage", :string},
    "source" =>
      {"Read individual records from one source instead of combining fixtures", {:enum, @sources}},
    "derby_only" => {"Filter to supported traditional Brazilian rivalries", :boolean},
    "completed_only" => {"Include only fixtures with both scores recorded", :boolean}
  }

  @pagination %{
    "limit" => {"Items per page, default 20", {:integer, 1, 200}},
    "offset" => {"Offset for the next page", {:integer, 0, 1_000_000}}
  }

  @player_filters %{
    "name" => {"Case- and accent-insensitive player name substring", :string},
    "nationality" => {"FIFA nationality, such as Brazil", :string},
    "club" => {"Club name or substring in the FIFA snapshot", :string},
    "position" =>
      {"FIFA position code or role such as forwards, midfielders, defenders or goalkeepers",
       :string},
    "domestic_only" => {"Only players with a club linked to the match datasets", :boolean}
  }

  @tools %{
    "find_matches" =>
      {"Find scores and fixtures, including latest meetings, date ranges, derbies and finals. Sorted newest first.",
       [], Map.merge(@filters, @pagination)},
    "team_record" =>
      {"Calculate wins, draws, losses, goals and win rates by season, competition and venue for one team.",
       ["team"], @filters},
    "head_to_head" =>
      {"Compare two teams and list their meetings with scores and dates.", ~w(team opponent),
       Map.merge(@filters, @pagination)},
    "find_players" =>
      {"Search the FIFA snapshot and rank player ratings, with attributes and club summaries.",
       [], Map.merge(@player_filters, @pagination)},
    "standings" =>
      {"Calculate season standings from results, including the champion and relegation positions when league coverage is complete.",
       ["season"], Map.take(@filters, ~w(season competition))},
    "competition_results" =>
      {"Get fixtures and results for a competition. For cups, also return known bracket ties with legs and aggregate scores. Set a season to focus the bracket.",
       ["competition"], Map.merge(@filters, @pagination)},
    "match_statistics" =>
      {"Calculate average goals, home and away outcomes, season trends and biggest wins by goal margin.",
       [], Map.merge(@filters, @pagination)},
    "rank_teams" =>
      {"Rank teams by win rate, goals scored, points or wins. Set venue for home or away rankings and min_matches to exclude small samples.",
       [],
       @filters
       |> Map.drop(~w(team opponent))
       |> Map.merge(@pagination)
       |> Map.merge(%{
         "metric" =>
           {"Ranking metric, default win_rate", {:enum, ~w(win_rate goals_for points wins)}},
         "min_matches" =>
           {"Minimum scored matches for inclusion, default 1", {:integer, 1, 100_000}}
       })},
    "club_profile" =>
      {"Link a club's match record and FIFA roster through its canonical team name.", ["team"],
       Map.take(@filters, ~w(team season competition)) |> Map.put("limit", @pagination["limit"])},
    "top_scorers" =>
      {"Check whether the datasets support individual goal totals.", [],
       Map.take(@filters, ~w(competition season))},
    "dataset_coverage" => {"Report loaded record counts for all six files.", [], %{}}
  }

  def main(_args) do
    directory = System.get_env("SOCCER_DATA_DIR", Path.expand("data/kaggle"))
    data = Data.load(directory)

    IO.stream(:stdio, :line)
    |> Enum.each(fn line ->
      case handle(line, data) do
        nil -> :ok
        response -> IO.puts(JSON.encode!(response))
      end
    end)
  end

  def handle(line, data) do
    case JSON.decode(line) do
      {:ok, request} -> respond(request, data)
      {:error, _} -> error(nil, -32700, "Parse error")
    end
  end

  defp respond(%{"jsonrpc" => "2.0", "method" => method} = request, data)
       when is_binary(method) do
    case Map.fetch(request, "id") do
      :error ->
        nil

      {:ok, id} when is_binary(id) or is_integer(id) ->
        case dispatch(method, Map.get(request, "params", %{}), data) do
          {:ok, result} -> %{jsonrpc: "2.0", id: id, result: result}
          {:error, code, message} -> error(id, code, message)
        end

      _ ->
        error(nil, -32600, "Invalid request ID")
    end
  end

  defp respond(_, _), do: error(nil, -32600, "Invalid request")

  defp error(id, code, message),
    do: %{jsonrpc: "2.0", id: id, error: %{code: code, message: message}}

  defp dispatch(_, params, _) when not is_map(params),
    do: {:error, -32602, "Parameters must be an object"}

  defp dispatch("initialize", %{"protocolVersion" => requested}, _) when is_binary(requested) do
    {:ok,
     %{
       protocolVersion: if(requested in @versions, do: requested, else: hd(@versions)),
       serverInfo: @server,
       capabilities: %{tools: %{}},
       instructions:
         "Use these tools to translate Brazilian soccer questions into dataset queries. Dates and seasons can differ. FIFA clubs are snapshot affiliations. Report coverage limitations and paginate when appropriate."
     }}
  end

  defp dispatch("initialize", _, _), do: {:error, -32602, "protocolVersion is required"}
  defp dispatch("ping", _, _), do: {:ok, %{}}

  defp dispatch("tools/list", _, _) do
    tools =
      @tools
      |> Enum.sort()
      |> Enum.map(fn {name, {description, required, fields}} ->
        properties =
          Map.new(fields, fn {key, {help, type}} ->
            {key, Map.put(schema(type), :description, help)}
          end)

        %{
          name: name,
          description: description,
          annotations: %{readOnlyHint: true},
          inputSchema: %{
            type: "object",
            properties: properties,
            required: required,
            additionalProperties: false
          }
        }
      end)

    {:ok, %{tools: tools}}
  end

  defp dispatch("tools/call", %{"name" => name} = params, data) when is_binary(name) do
    args = Map.get(params, "arguments", %{})

    case Map.fetch(@tools, name) do
      {:ok, {_, required, fields}} ->
        case validate(args, required, fields) do
          :ok ->
            result = Query.run(data, name, args)

            {:ok,
             %{structuredContent: result, content: [%{type: "text", text: JSON.encode!(result)}]}}

          {:error, message} ->
            {:ok, %{isError: true, content: [%{type: "text", text: message}]}}
        end

      :error ->
        {:error, -32602, "Unknown tool: #{name}"}
    end
  end

  defp dispatch("tools/call", _, _), do: {:error, -32602, "Tool name is required"}
  defp dispatch(_, _, _), do: {:error, -32601, "Method not found"}

  defp schema(:date), do: %{type: "string"}
  defp schema({:enum, values}), do: %{type: "string", enum: values}
  defp schema({:integer, min, max}), do: %{type: "integer", minimum: min, maximum: max}
  defp schema(type), do: %{type: Atom.to_string(type)}

  defp validate(args, required, fields) when is_map(args) do
    missing = Enum.reject(required, &Map.has_key?(args, &1))

    invalid =
      Enum.find(args, fn {key, value} ->
        case Map.fetch(fields, key) do
          {:ok, {_, type}} -> not valid?(value, type)
          :error -> true
        end
      end)

    cond do
      missing != [] ->
        {:error, "Missing arguments: #{Enum.join(missing, ", ")}"}

      invalid != nil ->
        {:error, "Invalid argument: #{elem(invalid, 0)}"}

      args["opponent"] && !args["team"] ->
        {:error, "opponent requires team"}

      args["date_from"] && args["date_to"] &&
          Date.after?(Data.date(args["date_from"]), Data.date(args["date_to"])) ->
        {:error, "date_from must precede or equal date_to"}

      true ->
        :ok
    end
  end

  defp validate(_, _, _), do: {:error, "arguments must be an object"}

  defp valid?(value, :date), do: is_binary(value) and Data.date(value) != nil
  defp valid?(value, :string), do: is_binary(value) and Data.normalize(value) != ""
  defp valid?(value, :boolean), do: is_boolean(value)
  defp valid?(value, {:enum, options}), do: value in options

  defp valid?(value, {:integer, min, max}),
    do: is_integer(value) and value >= min and value <= max
end
