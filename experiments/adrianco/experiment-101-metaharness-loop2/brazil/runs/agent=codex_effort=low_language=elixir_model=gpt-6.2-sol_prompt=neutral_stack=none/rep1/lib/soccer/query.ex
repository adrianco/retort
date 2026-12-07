defmodule Soccer.Query do
  @moduledoc "Queries the soccer graph and calculates results from scored fixtures."
  alias Soccer.Data

  @forwards ~w(LS ST RS LW LF CF RF RW)
  @derbies [
    ~w(flamengo fluminense),
    ~w(flamengo vasco),
    ~w(botafogo flamengo),
    ~w(fluminense vasco),
    ~w(botafogo fluminense),
    ~w(botafogo vasco),
    ~w(corinthians palmeiras),
    ~w(corinthians santos),
    ["corinthians", "sao paulo"],
    ~w(palmeiras santos),
    ["palmeiras", "sao paulo"],
    ["santos", "sao paulo"],
    ~w(gremio internacional),
    ["atletico mg", "cruzeiro"],
    ["athletico pr", "coritiba"],
    ~w(bahia vitoria),
    ~w(ceara fortaleza),
    ~w(nautico sport),
    ["santa cruz", "sport"],
    ["nautico", "santa cruz"],
    ["goias", "vila nova"],
    ~w(paysandu remo)
  ]
  @derby_pairs MapSet.new(Enum.map(@derbies, &Enum.sort/1))

  def call(data, "sources", _args) do
    files =
      data.sources
      |> Enum.map(fn {file, rows} -> %{file: file, rows: length(rows)} end)
      |> Enum.sort_by(& &1.file)

    %{files: files, distinct_fixtures: length(data.matches)}
  end

  def call(data, "matches", args) do
    rows = filtered(data, args)
    page(rows, args, :matches, &public_match/1)
  end

  def call(data, "team_record", %{"team" => team} = args) do
    rows = filtered(data, args)
    id = Data.team(team)

    %{
      team: team,
      record: record(rows, id),
      competitions: breakdown(rows, id, & &1.competition),
      seasons: breakdown(rows, id, & &1.season),
      home: rows |> Enum.filter(&(&1.home_id == id)) |> record(id),
      away: rows |> Enum.filter(&(&1.away_id == id)) |> record(id)
    }
  end

  def call(data, "head_to_head", %{"team" => team, "opponent" => opponent} = args) do
    rows = filtered(data, args)

    rows
    |> page(args, :matches, &public_match/1)
    |> Map.merge(%{team: team, opponent: opponent, record: record(rows, Data.team(team))})
  end

  def call(data, "players", args) do
    players = player_rows(data, args)

    result = page(players, args, :players, &Map.drop(&1, [:name_key, :club_id]))

    if args["group_by_club"] do
      clubs =
        players
        |> Enum.reject(&(&1.club_id == ""))
        |> Enum.group_by(& &1.club_id)
        |> Enum.map(fn {_id, roster} ->
          ratings = for player <- roster, is_integer(player.overall), do: player.overall

          %{
            club: hd(roster).club,
            players: length(roster),
            average_overall: average(Enum.sum(ratings), length(ratings))
          }
        end)
        |> Enum.sort_by(&{-&1.players, &1.club})

      Map.put(result, :clubs, clubs)
    else
      result
    end
  end

  def call(data, "club_profile", %{"team" => team} = args) do
    club = Data.team(team)
    players = player_rows(data, Map.put(args, "club", team))
    ratings = for p <- players, is_integer(p.overall), do: p.overall

    page(players, args, :players, &Map.drop(&1, [:name_key, :club_id]))
    |> Map.merge(%{
      team: team,
      average_overall: average(Enum.sum(ratings), length(ratings)),
      competitions: breakdown(filtered(data, args), club, & &1.competition)
    })
  end

  def call(data, "standings", %{"season" => season} = args) do
    competition = Data.competition(args["competition"] || "Serie A")

    if competition in ["Brasileirão Série A", "Série B"] do
      rows = filtered(data, Map.put(args, "competition", competition))
      standings = ranking(rows, "points", nil)
      size = length(standings)
      counts = Enum.frequencies_by(Enum.filter(rows, &played?/1), &{&1.home_id, &1.away_id})

      complete =
        size >= 2 and map_size(counts) == size * (size - 1) and
          Enum.all?(counts, fn {_, count} -> count == 1 end)

      %{
        competition: competition,
        season: season,
        complete_double_round_robin: complete,
        champion: if(complete && standings != [], do: hd(standings).team),
        relegation_places:
          if(complete and size == 20 and season >= 2006, do: Enum.take(standings, -4), else: []),
        standings: standings,
        note:
          "Calculated from scores. Points deductions, competition-specific tie-breaks and administrative decisions are outside this dataset."
      }
    else
      {:error,
       "Standings are available for Série A and Série B. Use bracket for knockout stages."}
    end
  end

  def call(data, "bracket", %{"season" => season} = args) do
    comp = Data.competition(args["competition"] || "Libertadores")
    rows = filtered(data, Map.put(args, "competition", comp))

    stages =
      rows
      |> Enum.reject(&(&1.stage == "group stage"))
      |> Enum.group_by(&(&1.stage || if(&1.round, do: "round #{&1.round}", else: "unknown")))
      |> Enum.sort_by(fn {_stage, fixtures} ->
        fixtures
        |> Enum.map(&(&1.date && Date.to_iso8601(&1.date)))
        |> Enum.reject(&is_nil/1)
        |> Enum.min(fn -> "" end)
      end)
      |> Enum.map(fn {stage, fixtures} ->
        ties =
          fixtures
          |> Enum.group_by(&Enum.sort([&1.home_id, &1.away_id]))
          |> Enum.sort_by(&elem(&1, 0))
          |> Enum.map(fn {teams, legs} ->
            %{teams: teams, legs: Enum.map(Enum.reverse(legs), &public_match/1)}
          end)

        %{stage: stage, ties: ties}
      end)

    %{season: season, competition: comp, stages: stages}
  end

  def call(data, "statistics", args) do
    rows = filtered(data, args)
    played = Enum.filter(rows, &played?/1)
    total = length(played)
    goals = Enum.sum(Enum.map(played, &(&1.home_goal + &1.away_goal)))
    wins = Enum.count(played, &(&1.home_goal > &1.away_goal))
    draws = Enum.count(played, &(&1.home_goal == &1.away_goal))

    biggest =
      played
      |> Enum.sort_by(&abs(&1.home_goal - &1.away_goal), :desc)
      |> Enum.reject(&(&1.home_goal == &1.away_goal))
      |> Enum.take(args["limit"] || 10)

    %{
      fixtures: length(rows),
      played: total,
      goals: goals,
      goals_per_match: average(goals, total),
      home_win_rate: percentage(wins, total),
      away_win_rate: percentage(total - wins - draws, total),
      draw_rate: percentage(draws, total),
      biggest_wins: Enum.map(biggest, &public_match/1),
      seasons:
        rows
        |> Enum.group_by(& &1.season)
        |> Enum.sort()
        |> Enum.map(fn {season, fixtures} ->
          scores = Enum.filter(fixtures, &played?/1)
          goals = Enum.sum(Enum.map(scores, &(&1.home_goal + &1.away_goal)))

          %{
            season: season,
            fixtures: length(fixtures),
            played: length(scores),
            goals: goals,
            goals_per_match: average(goals, length(scores))
          }
        end)
    }
  end

  def call(data, "rank_teams", args) do
    rows = filtered(data, Map.delete(args, "venue"))
    metric = args["metric"] || "win_rate"
    minimum = args["minimum_played"] || 1

    teams =
      rows
      |> ranking(metric, args["venue"])
      |> Enum.filter(&(&1.played >= minimum))

    page(teams, args, :teams, & &1)
  end

  def call(_data, "top_scorers", _args) do
    %{
      available: false,
      reason:
        "The CSVs contain team scores and FIFA skill ratings. They have no individual goal events or season goal totals."
    }
  end

  defp filtered(data, args) do
    team = optional(args["team"], &Data.team/1)
    opponent = optional(args["opponent"], &Data.team/1)
    competition = optional(args["competition"], &Data.competition/1)
    stage = optional(args["stage"], &Data.key/1)
    from = optional(args["date_from"], &Data.date/1)
    to = optional(args["date_to"], &Data.date/1)
    rows = if args["source"], do: Map.fetch!(data.sources, args["source"]), else: data.matches

    rows
    |> Enum.filter(fn m ->
      (is_nil(args["scored"]) or args["scored"] == played?(m)) and
        (is_nil(team) or team_at?(m, team, args["venue"])) and
        (is_nil(opponent) or
           ((m.home_id == opponent and (is_nil(team) or m.away_id == team)) or
              (m.away_id == opponent and (is_nil(team) or m.home_id == team)))) and
        (is_nil(competition) or m.competition == competition) and
        (is_nil(args["season"]) or m.season == args["season"]) and
        (is_nil(args["seasons"]) or m.season in args["seasons"]) and
        (is_nil(args["round"]) or m.round == args["round"]) and
        (is_nil(stage) or Data.key(m.stage) == stage) and
        (is_nil(from) or (not is_nil(m.date) and Date.compare(m.date, from) != :lt)) and
        (is_nil(to) or (not is_nil(m.date) and Date.compare(m.date, to) != :gt)) and
        (args["derbies"] != true or
           MapSet.member?(@derby_pairs, Enum.sort([m.home_id, m.away_id])))
    end)
    |> Enum.sort_by(&{(&1.date && Date.to_gregorian_days(&1.date)) || 0, &1.id}, :desc)
  end

  defp optional(nil, _function), do: nil
  defp optional(value, function), do: function.(value)

  defp team_at?(m, team, "home"), do: m.home_id == team
  defp team_at?(m, team, "away"), do: m.away_id == team
  defp team_at?(m, team, _), do: m.home_id == team or m.away_id == team

  defp player_rows(data, args) do
    name = optional(args["name"], &Data.key/1)
    nationality = optional(args["nationality"], &Data.key/1)

    nationality =
      if nationality in ["brazilian", "brasil", "brasileiro"], do: "brazil", else: nationality

    club = optional(args["club"], &Data.team/1)
    position = optional(args["position"], &String.upcase/1)

    Enum.filter(data.players, fn p ->
      (args["brazilian_clubs"] != true or MapSet.member?(data.brazilian_clubs, p.club_id)) and
        (is_nil(name) or String.contains?(p.name_key, name)) and
        (is_nil(nationality) or Data.key(p.nationality) == nationality) and
        (is_nil(club) or p.club_id == club) and
        (is_nil(position) or p.position == position or
           (position in ["FORWARD", "FORWARDS"] and p.position in @forwards))
    end)
  end

  defp played?(m), do: is_integer(m.home_goal) and is_integer(m.away_goal)

  defp record(rows, team) do
    base = %{played: 0, wins: 0, draws: 0, losses: 0, goals_for: 0, goals_against: 0}

    result =
      rows
      |> Enum.filter(&played?/1)
      |> Enum.reduce(base, fn m, acc ->
        {gf, ga} =
          if m.home_id == team, do: {m.home_goal, m.away_goal}, else: {m.away_goal, m.home_goal}

        outcome =
          cond do
            gf > ga -> :wins
            gf < ga -> :losses
            true -> :draws
          end

        %{
          acc
          | played: acc.played + 1,
            goals_for: acc.goals_for + gf,
            goals_against: acc.goals_against + ga
        }
        |> Map.update!(outcome, &(&1 + 1))
      end)

    Map.merge(result, %{
      fixtures: length(rows),
      points: 3 * result.wins + result.draws,
      goal_difference: result.goals_for - result.goals_against,
      win_rate: percentage(result.wins, result.played)
    })
  end

  defp breakdown(rows, team, group) do
    rows
    |> Enum.group_by(group)
    |> Enum.sort()
    |> Enum.map(fn {label, fixtures} -> %{group: label, record: record(fixtures, team)} end)
  end

  defp ranking(rows, metric, venue) do
    rows
    |> Enum.flat_map(fn m ->
      case venue do
        "home" -> [{m.home_id, m}]
        "away" -> [{m.away_id, m}]
        _ -> [{m.home_id, m}, {m.away_id, m}]
      end
    end)
    |> Enum.group_by(&elem(&1, 0), &elem(&1, 1))
    |> Enum.map(fn {team, fixtures} ->
      match = hd(fixtures)
      label = if match.home_id == team, do: match.home, else: match.away
      Map.merge(record(fixtures, team), %{team: label, team_id: team})
    end)
    |> Enum.sort_by(fn r ->
      value =
        case metric do
          "goals_for" -> r.goals_for
          "wins" -> r.wins
          "win_rate" -> r.wins / max(r.played, 1)
          "points" -> r.points
        end

      {-value, -r.wins, -r.goal_difference, -r.goals_for, r.team_id}
    end)
    |> Enum.with_index(1)
    |> Enum.map(fn {r, rank} -> Map.put(r, :rank, rank) end)
  end

  defp average(_, 0), do: nil
  defp average(sum, n), do: Float.round(sum / n, 3)
  defp percentage(_, 0), do: nil
  defp percentage(sum, n), do: Float.round(100 * sum / n, 2)

  defp page(rows, args, key, format) do
    limit = args["limit"] || 20
    offset = args["offset"] || 0
    total = length(rows)
    result = rows |> Enum.slice(offset, limit) |> Enum.map(format)

    %{
      key => result,
      total: total,
      offset: offset,
      next_offset: if(offset + limit < total, do: offset + limit)
    }
  end

  defp public_match(m) do
    %{m | date: m.date && Date.to_iso8601(m.date)}
  end
end
