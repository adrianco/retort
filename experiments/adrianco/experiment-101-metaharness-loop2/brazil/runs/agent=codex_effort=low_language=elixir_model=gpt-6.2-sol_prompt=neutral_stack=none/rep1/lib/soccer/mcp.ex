defmodule Soccer.MCP do
  @moduledoc "MCP JSON-RPC server over newline-delimited standard input and output."

  alias Soccer.{Data, Query}

  @version "2025-11-25"
  @server %{name: "brazilian-soccer", version: "1.0.0"}
  @match_files ~w(Brasileirao_Matches.csv Brazilian_Cup_Matches.csv Libertadores_Matches.csv BR-Football-Dataset.csv novo_campeonato_brasileiro.csv)
  @text %{type: "string", minLength: 1}
  @year %{type: "integer", minimum: 1900, maximum: 2100}
  @page %{
    "limit" => %{type: "integer", minimum: 1, maximum: 200},
    "offset" => %{type: "integer", minimum: 0}
  }
  @filters %{
    "team" => Map.put(@text, :description, "Team name, with optional state suffix."),
    "opponent" => Map.put(@text, :description, "Second team in the same fixture."),
    "venue" => %{type: "string", enum: ~w(home away either)},
    "competition" =>
      Map.put(
        @text,
        :description,
        "Examples include Serie A, Copa do Brasil, Libertadores, Série B and Série C."
      ),
    "season" => @year,
    "seasons" => %{type: "array", minItems: 1, items: @year},
    "date_from" => Map.put(@text, :description, "Inclusive YYYY-MM-DD or DD/MM/YYYY."),
    "date_to" => Map.put(@text, :description, "Inclusive YYYY-MM-DD or DD/MM/YYYY."),
    "stage" =>
      Map.put(
        @text,
        :description,
        "Examples include final, semifinals, quarterfinals, round of 16 and group stage."
      ),
    "scored" => %{
      type: "boolean",
      description: "True for recorded scores, false for fixtures without a recorded score."
    },
    "round" => %{type: "integer", minimum: 1},
    "derbies" => %{
      type: "boolean",
      description: "Only return fixtures between traditional rivals."
    },
    "source" => %{
      type: "string",
      enum: @match_files,
      description: "Search one CSV directly. Omit to use the merged fixtures."
    }
  }
  @players %{
    "brazilian_clubs" => %{
      type: "boolean",
      description: "Only clubs present in a Brazilian domestic match dataset."
    },
    "group_by_club" => %{
      type: "boolean",
      description: "Include counts and average ratings for matching players by club."
    },
    "name" => Map.put(@text, :description, "Case- and accent-insensitive name substring."),
    "nationality" => @text,
    "club" => @text,
    "position" =>
      Map.put(@text, :description, "FIFA position code or forward for all attacking positions.")
  }

  def tools do
    [
      tool("sources", "List the six local datasets and their row counts.", %{}),
      tool(
        "matches",
        "Find fixtures and scores, newest first. Filter by either team, two opponents, home/away, dates, season, competition, stage or derbies.",
        Map.merge(@filters, @page)
      ),
      tool(
        "team_record",
        "Calculate a team's wins, draws, losses, goals and win rate. Includes home, away, season and competition breakdowns.",
        @filters,
        ["team"]
      ),
      tool(
        "head_to_head",
        "Compare two teams, including matches and the first team's win/draw/loss record over all matching fixtures.",
        Map.merge(@filters, @page),
        ["team", "opponent"]
      ),
      tool(
        "players",
        "Find FIFA snapshot players, highest overall first. Includes position, club, ratings, physical and skill attributes.",
        Map.merge(@players, @page)
      ),
      tool(
        "club_profile",
        "Join a club's FIFA snapshot roster and average rating with its match competition records.",
        Map.merge(
          @filters,
          Map.merge(Map.drop(@players, ["club", "group_by_club", "brazilian_clubs"]), @page)
        ),
        ["team"]
      ),
      tool(
        "standings",
        "Calculate league standings and relegation places from scores. Defaults to Brasileirão Série A. Incomplete seasons are flagged.",
        Map.take(@filters, ~w(season competition source)),
        ["season"]
      ),
      tool(
        "bracket",
        "Get knockout ties and their legs by stage and season. Defaults to Copa Libertadores.",
        Map.take(@filters, ~w(season competition source)),
        ["season"]
      ),
      tool(
        "statistics",
        "Aggregate goals per match, home/away win rates, season comparisons and largest winning margins.",
        Map.put(@filters, "limit", @page["limit"])
      ),
      tool(
        "rank_teams",
        "Rank teams by goals scored, wins, points or win rate. Set venue for home/away and minimum_played for sample size.",
        @filters
        |> Map.merge(@page)
        |> Map.merge(%{
          "metric" => %{type: "string", enum: ~w(goals_for wins points win_rate)},
          "minimum_played" => %{type: "integer", minimum: 1}
        })
      ),
      tool(
        "top_scorers",
        "Check whether the datasets can answer individual season goal rankings.",
        Map.take(@filters, ~w(competition season))
      )
    ]
  end

  defp tool(name, description, properties, required \\ []) do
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
  end

  def main(args) do
    directory =
      case args do
        [path] -> path
        [] -> System.get_env("SOCCER_DATA_DIR") || "data/kaggle"
        _ -> raise ArgumentError, "usage: soccer [data-directory]"
      end

    data = Data.load(directory)

    IO.stream(:stdio, :line)
    |> Enum.each(fn line ->
      case handle_line(data, line) do
        nil -> :ok
        response -> IO.puts(JSON.encode!(response))
      end
    end)
  end

  def handle_line(data, line) do
    case JSON.decode(line) do
      {:ok, message} -> handle(data, message)
      {:error, _} -> error(nil, -32700, "Parse error")
    end
  end

  def handle(data, %{"jsonrpc" => "2.0", "method" => method, "id" => id} = request)
      when is_binary(method) and (is_binary(id) or is_integer(id)) do
    case dispatch(data, method, Map.get(request, "params", %{})) do
      {:ok, result} -> %{jsonrpc: "2.0", id: id, result: result}
      {:error, code, message} -> error(id, code, message)
    end
  end

  def handle(_data, %{"jsonrpc" => "2.0", "method" => method} = request)
      when is_binary(method) and not is_map_key(request, "id"), do: nil

  def handle(_data, _), do: error(nil, -32600, "Invalid request")

  defp dispatch(_data, "initialize", %{"protocolVersion" => version}) when is_binary(version) do
    negotiated =
      if version in [@version, "2025-06-18", "2025-03-26", "2024-11-05"],
        do: version,
        else: @version

    {:ok,
     %{
       protocolVersion: negotiated,
       capabilities: %{tools: %{}},
       serverInfo: @server,
       instructions:
         "Use these tools to answer soccer questions from fixed CSV snapshots. Report the scope and any missing data. Use the latest match from a prior result for follow-up score questions."
     }}
  end

  defp dispatch(_data, "initialize", _), do: {:error, -32602, "Expected protocolVersion"}
  defp dispatch(_data, "ping", _), do: {:ok, %{}}
  defp dispatch(_data, "tools/list", _), do: {:ok, %{tools: tools()}}

  defp dispatch(data, "tools/call", %{"name" => name} = params) do
    with %{inputSchema: schema} <- Enum.find(tools(), &(&1.name == name)),
         args = Map.get(params, "arguments", %{}),
         :ok <- validate(args, schema) do
      case Query.call(data, name, args) do
        {:error, reason} ->
          {:ok, %{isError: true, content: [%{type: "text", text: reason}]}}

        result ->
          {:ok,
           %{content: [%{type: "text", text: JSON.encode!(result)}], structuredContent: result}}
      end
    else
      nil -> {:error, -32602, "Unknown tool"}
      {:error, reason} -> {:error, -32602, reason}
    end
  end

  defp dispatch(_data, "tools/call", _),
    do: {:error, -32602, "Expected a tool name and arguments object"}

  defp dispatch(_data, _, _), do: {:error, -32601, "Method not found"}

  defp validate(args, schema) when is_map(args) do
    missing = Enum.reject(schema.required, &Map.has_key?(args, &1))

    invalid =
      Enum.find(Map.keys(args), fn key ->
        not valid?(args[key], schema.properties[key])
      end)

    from = Data.date(args["date_from"])
    to = Data.date(args["date_to"])

    cond do
      missing != [] ->
        {:error, "Missing argument #{hd(missing)}"}

      invalid ->
        {:error, "Invalid argument #{invalid}"}

      args["date_from"] && !from ->
        {:error, "Invalid date_from"}

      args["date_to"] && !to ->
        {:error, "Invalid date_to"}

      from && to && Date.compare(from, to) == :gt ->
        {:error, "date_from must precede date_to"}

      args["team"] && args["opponent"] && Data.team(args["team"]) == Data.team(args["opponent"]) ->
        {:error, "Team and opponent must be different"}

      args["venue"] in ["home", "away"] && !args["team"] &&
          !Map.has_key?(schema.properties, "metric") ->
        {:error, "A team is required for home or away filtering"}

      true ->
        :ok
    end
  end

  defp validate(_, _), do: {:error, "Expected an arguments object"}

  defp valid?(value, %{enum: allowed}), do: value in allowed
  defp valid?(value, %{type: "string"}), do: is_binary(value) and String.trim(value) != ""

  defp valid?(value, %{type: "integer"} = schema) do
    is_integer(value) and value >= schema.minimum and
      (not Map.has_key?(schema, :maximum) or value <= schema.maximum)
  end

  defp valid?(value, %{type: "array", items: type}),
    do: is_list(value) and value != [] and Enum.all?(value, &valid?(&1, type))

  defp valid?(value, %{type: "boolean"}), do: is_boolean(value)
  defp valid?(_, _), do: false

  defp error(id, code, message),
    do: %{jsonrpc: "2.0", id: id, error: %{code: code, message: message}}
end
