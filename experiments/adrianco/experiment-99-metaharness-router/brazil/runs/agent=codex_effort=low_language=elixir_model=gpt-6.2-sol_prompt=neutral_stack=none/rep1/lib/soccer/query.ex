defmodule Soccer.Query do
  @moduledoc "Read-only queries over the loaded soccer data."

  alias Soccer.Data

  @derbies [
    {"flamengo", "fluminense"},
    {"flamengo", "vasco"},
    {"botafogo", "flamengo"},
    {"botafogo", "fluminense"},
    {"botafogo", "vasco"},
    {"fluminense", "vasco"},
    {"corinthians", "palmeiras"},
    {"corinthians", "sao paulo"},
    {"corinthians", "santos"},
    {"palmeiras", "sao paulo"},
    {"palmeiras", "santos"},
    {"santos", "sao paulo"},
    {"gremio", "internacional"},
    {"atletico mineiro", "cruzeiro"},
    {"athletico paranaense", "coritiba"},
    {"bahia", "vitoria"},
    {"ceara", "fortaleza"},
    {"nautico", "sport"},
    {"santa cruz", "sport"},
    {"nautico", "santa cruz"},
    {"goias", "vila nova"},
    {"atletico goianiense", "goias"},
    {"abc", "america rn"}
  ]
  @derbies MapSet.new(@derbies)

  def run(data, "find_matches", args), do: page(matches(data, args), args)

  def run(data, "team_record", %{"team" => team} = args) do
    key = Data.team_key(team)
    fixtures = matches(data, args)

    %{
      team: team,
      record: record(fixtures, key),
      by_competition: grouped(fixtures, & &1.competition, &record(&1, key)),
      by_season: grouped(fixtures, & &1.season, &record(&1, key)),
      home: fixtures |> Enum.filter(&(&1.home_key == key)) |> record(key),
      away: fixtures |> Enum.filter(&(&1.away_key == key)) |> record(key)
    }
  end

  def run(data, "head_to_head", %{"team" => team, "opponent" => opponent} = args) do
    fixtures = matches(data, args)

    page(fixtures, args)
    |> Map.put(:records, [
      %{team: team, record: record(fixtures, Data.team_key(team))},
      %{team: opponent, record: record(fixtures, Data.team_key(opponent))}
    ])
  end

  def run(data, "find_players", args) do
    players =
      data.players
      |> Enum.filter(fn player ->
        text_matches?(player.name, args["name"]) and
          nationality_matches?(player.nationality, args["nationality"]) and
          (is_nil(args["club"]) or club_matches?(player, args["club"])) and
          position_matches?(player.position, args["position"]) and
          (args["domestic_only"] != true or MapSet.member?(data.clubs, player.club_key))
      end)
      |> Enum.sort_by(&{-(&1.overall || 0), -(&1.potential || 0), &1.name, &1.id})

    page(players, args)
    |> Map.put(
      :by_club,
      grouped(Enum.reject(players, &(&1.club == "")), & &1.club, fn club ->
        ratings = club |> Enum.map(& &1.overall) |> Enum.reject(&is_nil/1)
        %{players: length(club), average_overall: ratio(Enum.sum(ratings), length(ratings))}
      end)
    )
  end

  def run(data, "standings", %{"season" => season} = args) do
    competition = Data.competition(args["competition"] || "Série A")

    if competition in ["Brasileirão Série A", "Brasileirão Série B"] do
      fixtures = matches(data, %{"season" => season, "competition" => competition})
      table = rank(fixtures, "either", "points", 1)

      complete =
        length(table) > 1 and
          Enum.all?(table, &(&1.played == 2 * (length(table) - 1))) and
          length(fixtures) == length(table) * (length(table) - 1) and
          Enum.uniq_by(fixtures, &{&1.home_key, &1.away_key}) == fixtures

      table =
        table
        |> Enum.with_index(1)
        |> Enum.map(fn {row, rank} ->
          row
          |> Map.put(:rank, rank)
          |> Map.put(:champion, complete and rank == 1)
          |> Map.put(
            :relegation_position,
            complete and season >= 2006 and length(table) == 20 and rank >= 17
          )
        end)

      %{
        competition: competition,
        season: season,
        complete_round_robin: complete,
        standings: table,
        basis:
          "Recorded results, sorted by points, wins, goal difference and goals scored. Administrative adjustments and further official tie-breakers are outside the dataset."
      }
    else
      %{
        competition: competition,
        season: season,
        message:
          "This tool calculates league tables for Série A and Série B. Use competition_results for cup stages or Série C fixtures."
      }
    end
  end

  def run(data, "competition_results", %{"competition" => competition} = args) do
    fixtures = matches(data, args)
    result = page(fixtures, args)

    if Data.competition(competition) in ["Copa Libertadores", "Copa do Brasil"] do
      result
      |> Map.put(:bracket, page(bracket(fixtures), args))
      |> Map.put(
        :bracket_basis,
        "Bracket ties use recorded fixtures with known stages. Shootouts and advancement rules are not recorded."
      )
    else
      result
    end
  end

  def run(data, "match_statistics", args) do
    fixtures = matches(data, args)
    scored = Enum.filter(fixtures, &scored?/1)

    biggest =
      scored
      |> Enum.filter(&(&1.home_goal != &1.away_goal))
      |> Enum.sort_by(&abs(&1.home_goal - &1.away_goal), :desc)
      |> Enum.map(&Map.put(&1, :margin, abs(&1.home_goal - &1.away_goal)))

    summary(fixtures)
    |> Map.put(:by_season, grouped(fixtures, & &1.season, &summary/1))
    |> Map.put(:biggest_wins, page(biggest, args))
  end

  def run(data, "rank_teams", args) do
    location = args["venue"] || "either"
    fixtures = matches(data, Map.delete(args, "venue"))

    fixtures
    |> rank(location, args["metric"] || "win_rate", args["min_matches"] || 1)
    |> page(args)
  end

  def run(data, "club_profile", %{"team" => team} = args) do
    %{
      team: team,
      results: run(data, "team_record", Map.take(args, ~w(team season competition))),
      fifa_roster: run(data, "find_players", %{"club" => team, "limit" => args["limit"] || 10})
    }
  end

  def run(_data, "top_scorers", _args) do
    %{
      available: false,
      message:
        "The fixture datasets record team scores, with no player goal events. FIFA Finishing is a skill rating. Use rank_teams with the goals_for metric for team scoring totals."
    }
  end

  def run(data, "dataset_coverage", _args) do
    %{
      sources:
        Map.put(
          Map.new(data.raw, fn {file, rows} -> {file, length(rows)} end),
          "fifa_data.csv",
          length(data.players)
        ),
      combined_matches: length(data.matches)
    }
  end

  defp page(items, args) do
    limit = args["limit"] || 20
    offset = args["offset"] || 0
    total = length(items)

    %{
      total: total,
      offset: offset,
      items: Enum.slice(items, offset, limit),
      next_offset: if(offset + limit < total, do: offset + limit)
    }
  end

  defp matches(data, args) do
    team = args["team"] && Data.team_key(args["team"])
    opponent = args["opponent"] && Data.team_key(args["opponent"])
    competition = args["competition"] && Data.competition(args["competition"])
    stage = args["stage"] && stage_key(args["stage"])
    from = args["date_from"] && Data.date(args["date_from"]) |> iso()
    to = args["date_to"] && Data.date(args["date_to"]) |> iso()

    rows =
      case args["source"] do
        nil -> data.matches
        file -> Enum.sort_by(Map.fetch!(data.raw, file), &{&1.date || "", &1.time || ""}, :desc)
      end

    Enum.filter(rows, fn match ->
      team_matches?(match, team, args["venue"]) and
        (is_nil(opponent) or
           (match.home_key == team and match.away_key == opponent) or
           (match.away_key == team and match.home_key == opponent)) and
        (is_nil(competition) or match.competition == competition) and
        (is_nil(args["season"]) or match.season == args["season"]) and
        (is_nil(args["round"]) or match.round == args["round"]) and
        (is_nil(stage) or stage_key(match.stage) == stage) and
        (is_nil(from) or (match.date != nil and match.date >= from)) and
        (is_nil(to) or (match.date != nil and match.date <= to)) and
        (args["derby_only"] != true or MapSet.member?(@derbies, ordered_pair(match))) and
        (args["completed_only"] != true or scored?(match))
    end)
  end

  defp iso(nil), do: nil
  defp iso(date), do: Date.to_iso8601(date)

  defp ordered_pair(match) do
    [a, b] = Enum.sort([match.home_key, match.away_key])
    {a, b}
  end

  defp team_matches?(_, nil, _), do: true
  defp team_matches?(match, team, "home"), do: match.home_key == team
  defp team_matches?(match, team, "away"), do: match.away_key == team
  defp team_matches?(match, team, _), do: team in [match.home_key, match.away_key]

  defp stage_key(stage) do
    case Data.normalize(stage) do
      value when value in ["finals", "final"] ->
        "final"

      value when value in ["semifinal", "semi finals", "semifinais"] ->
        "semifinals"

      value when value in ["quarterfinal", "quarter finals", "quartas de final"] ->
        "quarterfinals"

      "oitavas de final" ->
        "round of 16"

      "fase de grupos" ->
        "group stage"

      value ->
        value
    end
  end

  defp text_matches?(_, nil), do: true

  defp text_matches?(value, term),
    do: String.contains?(Data.normalize(value), Data.normalize(term))

  defp club_matches?(player, club),
    do: Data.team_key(club) == player.club_key or text_matches?(player.club, club)

  defp nationality_matches?(_, nil), do: true

  defp nationality_matches?(value, term) do
    normalized = Data.normalize(term)

    Data.normalize(value) ==
      if(normalized in ~w(brazilian brasil brasileiro), do: "brazil", else: normalized)
  end

  defp position_matches?(_, nil), do: true

  defp position_matches?(position, term) do
    positions =
      case Data.normalize(term) do
        value when value in ~w(forward forwards attacker attackers) ->
          ~w(ls st rs lw lf cf rf rw)

        value when value in ~w(midfielder midfielders) ->
          ~w(lam cam ram lm lcm cm rcm rm ldm cdm rdm)

        value when value in ~w(defender defenders) ->
          ~w(lwb rwb lb lcb cb rcb rb)

        value when value in ~w(goalkeeper goalkeepers) ->
          ~w(gk)

        value ->
          [value]
      end

    Data.normalize(position) in positions
  end

  defp scored?(match), do: is_integer(match.home_goal) and is_integer(match.away_goal)

  defp record(matches, team) do
    matches
    |> Enum.filter(&scored?/1)
    |> Enum.map(fn match ->
      if match.home_key == team,
        do: {match.home_goal, match.away_goal},
        else: {match.away_goal, match.home_goal}
    end)
    |> count_results()
    |> Map.put(:fixtures, length(matches))
  end

  defp count_results(scores) do
    {wins, draws, losses, goals_for, goals_against} =
      Enum.reduce(scores, {0, 0, 0, 0, 0}, fn {f, a}, {w, d, l, gf, ga} ->
        {w + flag(f > a), d + flag(f == a), l + flag(f < a), gf + f, ga + a}
      end)

    played = length(scores)

    %{
      wins: wins,
      draws: draws,
      losses: losses,
      played: played,
      goals_for: goals_for,
      goals_against: goals_against,
      goal_difference: goals_for - goals_against,
      points: wins * 3 + draws,
      win_rate: ratio(wins * 100, played)
    }
  end

  defp flag(true), do: 1
  defp flag(false), do: 0
  defp ratio(_, 0), do: nil
  defp ratio(n, d), do: Float.round(n / d, 2)

  defp summary(matches) do
    results =
      matches
      |> Enum.filter(&scored?/1)
      |> Enum.map(&{&1.home_goal, &1.away_goal})
      |> count_results()

    %{
      fixtures: length(matches),
      played: results.played,
      home_wins: results.wins,
      draws: results.draws,
      away_wins: results.losses,
      home_win_rate: results.win_rate,
      home_goals: results.goals_for,
      away_goals: results.goals_against,
      average_goals: ratio(results.goals_for + results.goals_against, results.played)
    }
  end

  defp rank(fixtures, venue, metric, minimum) do
    fixtures
    |> Enum.flat_map(fn match ->
      [
        {match.home_key, match.home_team, "home", match},
        {match.away_key, match.away_team, "away", match}
      ]
    end)
    |> Enum.filter(fn {_, _, side, _} -> venue in ["either", side] end)
    |> Enum.group_by(&elem(&1, 0))
    |> Enum.map(fn {key, [{_, name, _, _} | _] = games} ->
      games |> Enum.map(&elem(&1, 3)) |> record(key) |> Map.merge(%{team: name, team_key: key})
    end)
    |> Enum.filter(&(&1.played >= minimum))
    |> Enum.sort_by(fn row ->
      score = Map.fetch!(row, String.to_existing_atom(metric))
      {-score, -row.wins, -row.goal_difference, -row.goals_for, row.team_key}
    end)
  end

  defp grouped(items, key, aggregate) do
    items
    |> Enum.group_by(key)
    |> Enum.sort_by(fn {value, _} -> value end)
    |> Enum.map(fn {value, group} -> %{group: value, statistics: aggregate.(group)} end)
  end

  defp bracket(matches) do
    matches
    |> Enum.filter(&(&1.stage in ["round of 16", "quarterfinals", "semifinals", "final"]))
    |> Enum.group_by(&{&1.season, &1.stage, ordered_pair(&1)})
    |> Enum.map(fn {{season, stage, {a, b}}, games} ->
      games = Enum.reverse(games)

      %{
        season: season,
        stage: stage,
        teams: [a, b],
        legs: games,
        aggregate_goals:
          if(Enum.all?(games, &scored?/1),
            do: [record(games, a).goals_for, record(games, b).goals_for]
          )
      }
    end)
    |> Enum.sort_by(
      &{&1.season,
       Enum.find_index(["round of 16", "quarterfinals", "semifinals", "final"], fn stage ->
         stage == &1.stage
       end), &1.teams}
    )
  end
end
