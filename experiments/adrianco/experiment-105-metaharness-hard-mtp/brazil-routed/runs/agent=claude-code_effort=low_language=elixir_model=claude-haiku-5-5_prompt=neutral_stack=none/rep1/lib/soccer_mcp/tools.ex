# Context: SoccerMcp.Tools — MCP tool definitions (JSON Schema) and their
# handlers. Each handler validates arguments at the boundary, normalizes team
# names, calls SoccerMcp.Query and formats a plain-text answer shaped like the
# examples in TASK.md. Errors are returned as {:error, message}, never raised.
# Used by: SoccerMcp.Server. Tests: test/soccer_mcp/tools_test.exs.

defmodule SoccerMcp.Tools do
  @moduledoc "MCP tools for natural-language soccer queries."

  alias SoccerMcp.{Query, Team}

  @default_limit 20
  @max_limit 200

  @doc "Tool descriptors returned for tools/list."
  def definitions do
    [
      tool(
        "find_matches",
        "Find matches by team, opponent, competition, season, date range or round.",
        %{
          team: str("Team name (any spelling, e.g. 'Flamengo' or 'Palmeiras-SP')"),
          opponent: str("Opponent team name"),
          venue: %{
            type: "string",
            enum: ["home", "away", "any"],
            description: "Venue of 'team' (default any)"
          },
          competition:
            str("Competition name substring, e.g. 'Brasileirao', 'Copa do Brasil', 'Libertadores'"),
          season: %{type: "integer", description: "Season year, e.g. 2023"},
          from: str("Start date YYYY-MM-DD"),
          to: str("End date YYYY-MM-DD"),
          round: str("Round or stage text, e.g. 'Final' or '22'"),
          limit: %{type: "integer", description: "Max matches listed (default 20)"}
        }
      ),
      tool(
        "team_record",
        "Win/draw/loss record, goals and win rate for a team.",
        %{
          team: str("Team name"),
          season: %{type: "integer", description: "Season year"},
          competition: str("Competition substring"),
          venue: %{
            type: "string",
            enum: ["home", "away", "any"],
            description: "Restrict to home or away games"
          }
        },
        ["team"]
      ),
      tool(
        "head_to_head",
        "Head-to-head record between two teams.",
        %{
          team_a: str("First team"),
          team_b: str("Second team"),
          competition: str("Competition substring")
        },
        ["team_a", "team_b"]
      ),
      tool(
        "standings",
        "Calculated league table for a competition and season.",
        %{
          competition: str("Competition (default 'Brasileirao')"),
          season: %{type: "integer", description: "Season year"}
        },
        ["season"]
      ),
      tool(
        "league_summary",
        "Goals per match, result percentages and biggest wins for a competition/season.",
        %{
          competition: str("Competition substring"),
          season: %{type: "integer", description: "Season year"}
        }
      ),
      tool(
        "search_players",
        "Search FIFA player data by name, nationality, club, position or rating.",
        %{
          name: str("Player name substring"),
          nationality: str("Nationality, e.g. 'Brazil'"),
          club: str("Club name substring, e.g. 'Flamengo'"),
          position: str("Position code, e.g. 'ST', 'GK'"),
          min_overall: %{type: "integer", description: "Minimum overall rating"},
          limit: %{type: "integer", description: "Max players listed (default 20)"}
        }
      )
    ]
  end

  @doc """
  Runs a tool. Returns {:ok, text} or {:error, message}. `data` is the map
  returned by `SoccerMcp.Store.data/0`.
  """
  @spec call(binary(), map(), map()) :: {:ok, binary()} | {:error, binary()}
  def call(name, args, data) when is_map(args) do
    handle(name, args, data)
  rescue
    e -> {:error, "Internal error: " <> Exception.message(e)}
  end

  def call(_name, _args, _data), do: {:error, "Arguments must be an object"}

  defp handle("find_matches", a, data) do
    with {:ok, opts} <- match_opts(a) do
      limit = limit(a)
      matches = Query.find_matches(data.matches, opts)
      header = matches_header(opts, length(matches))

      lines =
        matches
        |> Enum.take(limit)
        |> Enum.map(&format_match/1)

      footer =
        if length(matches) > limit,
          do: ["... #{length(matches) - limit} more matches in dataset"],
          else: []

      summary = head_to_head_line(data, opts)

      {:ok, Enum.join([header | lines] ++ footer ++ summary, "\n")}
    end
  end

  defp handle("team_record", a, data) do
    with {:ok, team} <- required(a, "team"),
         {:ok, opts} <- match_opts(Map.put(a, "team", team)) do
      key = Team.key(team)
      matches = Query.find_matches(data.matches, Keyword.put(opts, :team, key))
      r = Query.record(matches, key)

      {:ok,
       """
       #{Team.display(key)} record#{scope_label(Map.delete(a, "team"))}:
       - Matches: #{r.played}
       - Wins: #{r.wins}, Draws: #{r.draws}, Losses: #{r.losses}
       - Goals For: #{r.goals_for}, Goals Against: #{r.goals_against}
       - Win rate: #{r.win_rate}%\
       """}
    end
  end

  defp handle("head_to_head", a, data) do
    with {:ok, ta} <- required(a, "team_a"),
         {:ok, tb} <- required(a, "team_b") do
      ka = Team.key(ta)
      kb = Team.key(tb)
      %{record: r, matches: games} = Query.head_to_head(data.matches, ka, kb)

      lines = Enum.map(games, &format_match/1)

      {:ok,
       Enum.join(
         [
           "#{Team.display(ka)} vs #{Team.display(kb)} head-to-head in dataset (#{length(games)} matches):",
           "#{Team.display(ka)} #{r.wins} wins, #{r.draws} draws, #{r.losses} losses for #{Team.display(ka)}",
           "Goals: #{r.goals_for}-#{r.goals_against}"
           | lines
         ],
         "\n"
       )}
    end
  end

  defp handle("standings", a, data) do
    with {:ok, season} <- required_int(a, "season") do
      competition = string(a, "competition") || "Brasileirao"
      table = Query.standings(data.matches, competition, season)

      if table == [] do
        {:error, "No matches for competition '#{competition}' in #{season}"}
      else
        lines =
          table
          |> Enum.with_index(1)
          |> Enum.map(fn {r, i} ->
            "#{i}. #{Team.display(r.team)} - #{r.points} pts (#{r.wins}W, #{r.draws}D, #{r.losses}L) GF #{r.goals_for} GA #{r.goals_against}"
          end)

        {:ok,
         Enum.join(["#{competition} #{season} standings (calculated from matches):" | lines], "\n")}
      end
    end
  end

  defp handle("league_summary", a, data) do
    with {:ok, opts} <- match_opts(a) do
      matches = Query.find_matches(data.matches, Keyword.take(opts, [:competition, :season]))
      s = Query.league_summary(matches)

      wins =
        Enum.with_index(s.biggest_wins, 1)
        |> Enum.map(fn {m, i} -> "#{i}. #{format_match(m)}" end)

      {:ok,
       Enum.join(
         [
           "Matches: #{s.matches}",
           "Average goals per match: #{s.goals_per_match}",
           "Home win rate: #{s.home_win_pct}%, Draw rate: #{s.draw_pct}%, Away win rate: #{s.away_win_pct}%",
           "Biggest wins:" | wins
         ],
         "\n"
       )}
    end
  end

  defp handle("search_players", a, data) do
    with {:ok, min} <- optional_int(a, "min_overall") do
      players =
        Query.search_players(data.players,
          name: string(a, "name"),
          nationality: string(a, "nationality"),
          club: string(a, "club"),
          position: string(a, "position"),
          min_overall: min
        )

      if players == [] do
        {:ok, "No players found"}
      else
        lines =
          players
          |> Enum.take(limit(a))
          |> Enum.with_index(1)
          |> Enum.map(fn {p, i} ->
            "#{i}. #{p.name} - Overall: #{p.overall}, Position: #{p.position}, Club: #{p.club}, Nationality: #{p.nationality}"
          end)

        summary =
          if string(a, "club") do
            avg = Float.round(Enum.sum(Enum.map(players, &(&1.overall || 0))) / length(players), 1)
            ["Players found: #{length(players)} (avg overall: #{avg})"]
          else
            ["Players found: #{length(players)}"]
          end

        {:ok, Enum.join(summary ++ lines, "\n")}
      end
    end
  end

  defp handle(name, _a, _data), do: {:error, "Unknown tool: #{name}"}

  # --- argument handling -----------------------------------------------------

  defp match_opts(a) do
    with {:ok, season} <- optional_int(a, "season"),
         {:ok, from} <- optional_date(a, "from"),
         {:ok, to} <- optional_date(a, "to"),
         {:ok, venue} <- venue(a) do
      {:ok,
       [
         team: string(a, "team") && Team.key(string(a, "team")),
         opponent: string(a, "opponent") && Team.key(string(a, "opponent")),
         venue: venue,
         competition: string(a, "competition"),
         season: season,
         from: from,
         to: to,
         round: string(a, "round")
       ]
       |> Enum.reject(fn {_k, v} -> is_nil(v) end)}
    end
  end

  defp venue(a) do
    case string(a, "venue") do
      nil -> {:ok, :any}
      "any" -> {:ok, :any}
      "home" -> {:ok, :home}
      "away" -> {:ok, :away}
      other -> {:error, "venue must be home, away or any (got #{inspect(other)})"}
    end
  end

  defp required(a, key) do
    case string(a, key) do
      nil -> {:error, "Missing required argument: #{key}"}
      "" -> {:error, "Missing required argument: #{key}"}
      v -> {:ok, v}
    end
  end

  defp required_int(a, key) do
    case optional_int(a, key) do
      {:ok, nil} -> {:error, "Missing required argument: #{key}"}
      other -> other
    end
  end

  defp optional_int(a, key) do
    case Map.get(a, key) do
      nil ->
        {:ok, nil}

      n when is_integer(n) ->
        {:ok, n}

      s when is_binary(s) ->
        case Integer.parse(String.trim(s)) do
          {n, ""} -> {:ok, n}
          _ -> {:error, "#{key} must be an integer"}
        end

      _ ->
        {:error, "#{key} must be an integer"}
    end
  end

  defp optional_date(a, key) do
    case string(a, key) do
      nil ->
        {:ok, nil}

      s ->
        case Date.from_iso8601(s) do
          {:ok, d} -> {:ok, d}
          _ -> {:error, "#{key} must be a date in YYYY-MM-DD format"}
        end
    end
  end

  defp string(a, key) do
    case Map.get(a, key) do
      v when is_binary(v) ->
        case String.trim(v) do
          "" -> nil
          t -> t
        end

      _ ->
        nil
    end
  end

  defp limit(a) do
    case optional_int(a, "limit") do
      {:ok, n} when is_integer(n) and n > 0 -> min(n, @max_limit)
      _ -> @default_limit
    end
  end

  # --- formatting ------------------------------------------------------------

  defp format_match(m) do
    round_or_stage =
      case m.round || m.stage do
        nil -> ""
        r -> ", #{if m.round, do: "Round", else: "stage"} #{r}"
      end

    "#{Date.to_iso8601(m.date)}: #{Team.display(m.home)} #{m.home_goals}-#{m.away_goals} #{Team.display(m.away)} (#{m.competition} #{m.season}#{round_or_stage})"
  end

  defp matches_header(opts, count) do
    "Found #{count} matches" <> scope_label(opts)
  end

  defp scope_label(a) when is_map(a) do
    parts =
      [
        {string(a, "team"), "team"},
        {string(a, "competition"), "competition"},
        {string(a, "season"), "season"}
      ]
      |> Enum.reject(fn {v, _} -> is_nil(v) end)

    format_scope(parts)
  end

  defp scope_label(opts) when is_list(opts) do
    parts =
      [
        {opts[:team] && Team.display(opts[:team]), "team"},
        {opts[:competition], "competition"},
        {opts[:season], "season"}
      ]
      |> Enum.reject(fn {v, _} -> is_nil(v) end)

    format_scope(parts)
  end

  defp format_scope([]), do: ""

  defp format_scope(parts),
    do: " (" <> Enum.map_join(parts, ", ", fn {v, _} -> to_string(v) end) <> ")"

  defp head_to_head_line(data, opts) do
    case {opts[:team], opts[:opponent]} do
      {t, o} when is_binary(t) and is_binary(o) ->
        %{record: r} = Query.head_to_head(data.matches, t, o)

        [
          "",
          "Head-to-head in dataset: #{Team.display(t)} #{r.wins} wins, #{r.draws} draws, #{r.losses} losses"
        ]

      _ ->
        []
    end
  end

  defp tool(name, description, properties, required \\ []) do
    %{
      name: name,
      description: description,
      inputSchema: %{type: "object", properties: properties, required: required}
    }
  end

  defp str(description), do: %{type: "string", description: description}
end
