# Context: SoccerMcp.Query — pure query and statistics functions over the
# normalized match and player lists produced by SoccerMcp.Loader. No I/O.
# Covers: match filtering, team records (W/D/L, goals, win rate), head-to-head,
# league standings (3/1/0 points, standard tie-breaks), league summaries
# (average goals, home/draw/away percentages, biggest wins) and player search.
# Used by: SoccerMcp.Tools. Tests: test/soccer_mcp/query_test.exs.

defmodule SoccerMcp.Query do
  @moduledoc "Filtering, aggregation and search over normalized soccer data."

  alias SoccerMcp.Team

  @type venue :: :home | :away | :any

  @doc """
  Filters matches. Supported opts (all optional):
  `:team` (key), `:opponent` (key), `:venue` (:home | :away | :any),
  `:competition` (substring, accent-insensitive), `:season` (integer),
  `:from`/`:to` (Date), `:round` (substring of round or stage).
  Results are sorted by date, most recent first.
  """
  @spec find_matches([map()], keyword()) :: [map()]
  def find_matches(matches, opts \\ []) do
    matches
    |> by_team(opts[:team], opts[:venue] || :any)
    |> by_opponent(opts[:team], opts[:opponent])
    |> by_competition(opts[:competition])
    |> by_season(opts[:season])
    |> by_range(opts[:from], opts[:to])
    |> by_round(opts[:round])
    |> Enum.sort_by(& &1.date, {:desc, Date})
  end

  @doc "Win/draw/loss record and goals for `team` over the given matches."
  @spec record([map()], binary()) :: map()
  def record(matches, team) do
    base = %{played: 0, wins: 0, draws: 0, losses: 0, goals_for: 0, goals_against: 0}

    Enum.reduce(matches, base, fn m, acc ->
      {gf, ga} = sides(m, team)

      acc
      |> Map.update!(:played, &(&1 + 1))
      |> Map.update!(:goals_for, &(&1 + gf))
      |> Map.update!(:goals_against, &(&1 + ga))
      |> bump(outcome(gf, ga))
    end)
    |> Map.put(:win_rate, win_rate(matches, team))
  end

  defp win_rate([], _), do: 0.0

  defp win_rate(matches, team) do
    wins =
      Enum.count(matches, fn m ->
        {gf, ga} = sides(m, team)
        gf > ga
      end)

    Float.round(wins / length(matches) * 100, 1)
  end

  @doc "Head-to-head record of `a` against `b`, plus the matches (most recent first)."
  @spec head_to_head([map()], binary(), binary()) :: %{record: map(), matches: [map()]}
  def head_to_head(matches, a, b) do
    games = find_matches(matches, team: a, opponent: b)
    %{record: record(games, a), matches: games}
  end

  @doc """
  League table for a competition (substring match) and season. Points: 3 win,
  1 draw. Sorted by points, goal difference, goals for, then name.
  """
  @spec standings([map()], binary(), integer()) :: [map()]
  def standings(matches, competition, season) do
    games = find_matches(matches, competition: competition, season: season)

    games
    |> Enum.reduce(%{}, fn m, table ->
      table
      |> add_row(m.home, m.home_goals, m.away_goals)
      |> add_row(m.away, m.away_goals, m.home_goals)
    end)
    |> Enum.map(fn {team, row} -> Map.put(row, :team, team) end)
    |> Enum.sort_by(fn r -> {-r.points, -(r.goals_for - r.goals_against), -r.goals_for, r.team} end)
  end

  @doc "Summary statistics for matches: count, goals per match, result percentages, biggest wins."
  @spec league_summary([map()]) :: map()
  def league_summary([]),
    do: %{
      matches: 0,
      total_goals: 0,
      goals_per_match: 0.0,
      home_win_pct: 0.0,
      draw_pct: 0.0,
      away_win_pct: 0.0,
      biggest_wins: []
    }

  def league_summary(matches) do
    n = length(matches)
    total = Enum.sum(Enum.map(matches, &(&1.home_goals + &1.away_goals)))
    home = Enum.count(matches, &(&1.home_goals > &1.away_goals))
    draws = Enum.count(matches, &(&1.home_goals == &1.away_goals))
    away = n - home - draws

    %{
      matches: n,
      total_goals: total,
      goals_per_match: Float.round(total / n, 2),
      home_win_pct: pct(home, n),
      draw_pct: pct(draws, n),
      away_win_pct: pct(away, n),
      biggest_wins:
        matches
        |> Enum.reject(&(&1.home_goals == &1.away_goals))
        |> Enum.sort_by(&(-abs(&1.home_goals - &1.away_goals)))
        |> Enum.take(5)
    }
  end

  @doc """
  Searches players. Opts: `:name`, `:nationality`, `:club` (accent-insensitive
  substring), `:position` (exact, case-insensitive), `:min_overall` (integer).
  Sorted by overall rating, highest first.
  """
  @spec search_players([map()], keyword()) :: [map()]
  def search_players(players, opts \\ []) do
    players
    |> contains(:name, opts[:name])
    |> contains(:nationality, opts[:nationality])
    |> contains(:club, opts[:club])
    |> position(opts[:position])
    |> min_overall(opts[:min_overall])
    |> Enum.sort_by(&(-(&1.overall || 0)))
  end

  # --- helpers ---------------------------------------------------------------

  defp sides(%{home: team} = m, team), do: {m.home_goals, m.away_goals}
  defp sides(m, _team), do: {m.away_goals, m.home_goals}

  defp outcome(gf, ga) when gf > ga, do: :win
  defp outcome(gf, ga) when gf < ga, do: :loss
  defp outcome(_, _), do: :draw

  defp bump(acc, :win), do: Map.update!(acc, :wins, &(&1 + 1))
  defp bump(acc, :draw), do: Map.update!(acc, :draws, &(&1 + 1))
  defp bump(acc, :loss), do: Map.update!(acc, :losses, &(&1 + 1))

  defp add_row(table, team, gf, ga) do
    row =
      Map.get(table, team, %{
        played: 0,
        wins: 0,
        draws: 0,
        losses: 0,
        goals_for: 0,
        goals_against: 0,
        points: 0
      })

    row =
      row
      |> Map.update!(:played, &(&1 + 1))
      |> Map.update!(:goals_for, &(&1 + gf))
      |> Map.update!(:goals_against, &(&1 + ga))
      |> bump(outcome(gf, ga))

    row = Map.put(row, :points, row.wins * 3 + row.draws)
    Map.put(table, team, row)
  end

  defp by_team(ms, nil, _), do: ms
  defp by_team(ms, team, :home), do: Enum.filter(ms, &(&1.home == team))
  defp by_team(ms, team, :away), do: Enum.filter(ms, &(&1.away == team))
  defp by_team(ms, team, :any), do: Enum.filter(ms, &(&1.home == team or &1.away == team))

  defp by_opponent(ms, _team, nil), do: ms
  defp by_opponent(ms, nil, opp), do: Enum.filter(ms, &(&1.home == opp or &1.away == opp))

  defp by_opponent(ms, team, opp),
    do:
      Enum.filter(
        ms,
        &((&1.home == team and &1.away == opp) or (&1.home == opp and &1.away == team))
      )

  defp by_competition(ms, nil), do: ms

  defp by_competition(ms, term),
    do: Enum.filter(ms, &String.contains?(Team.fold(&1.competition), Team.fold(term)))

  defp by_season(ms, nil), do: ms
  defp by_season(ms, season), do: Enum.filter(ms, &(&1.season == season))

  defp by_range(ms, nil, nil), do: ms

  defp by_range(ms, from, to) do
    Enum.filter(ms, fn m ->
      (is_nil(from) or Date.compare(m.date, from) != :lt) and
        (is_nil(to) or Date.compare(m.date, to) != :gt)
    end)
  end

  defp by_round(ms, nil), do: ms

  # Cup finals are not labelled "Final" in the Copa do Brasil data; the final is
  # the highest-numbered knockout round of each competition/season.
  defp by_round(ms, term) do
    if Team.fold(term) == "final" do
      finals = final_rounds(ms)

      Enum.filter(ms, fn m ->
        String.contains?(Team.fold("#{m.round} #{m.stage}"), "final") or
          MapSet.member?(finals, {m.competition, m.season, m.round})
      end)
    else
      Enum.filter(ms, fn m ->
        String.contains?(Team.fold(m.round || m.stage || ""), Team.fold(term))
      end)
    end
  end

  # The last knockout round of a season is treated as the final only when it has
  # at most two matches (the two legs of a final); otherwise the dataset is
  # incomplete for that season and no final is reported.
  defp final_rounds(ms) do
    ms
    |> Enum.reject(&(is_nil(&1.round) or league?(&1.competition)))
    |> Enum.group_by(&{&1.competition, &1.season})
    |> Enum.flat_map(fn {{competition, season}, games} ->
      # A season with an explicitly labelled final needs no inference.
      if Enum.any?(games, &labelled_final?/1),
        do: [],
        else: heuristic_final(games, competition, season)
    end)
    |> MapSet.new()
  end

  defp heuristic_final(games, competition, season) do
    last = games |> Enum.map(& &1.round) |> Enum.max_by(&round_number/1)
    in_last = Enum.count(games, &(&1.round == last))
    if in_last <= 2, do: [{competition, season, last}], else: []
  end

  defp labelled_final?(m), do: String.contains?(Team.fold("#{m.round} #{m.stage}"), "final")

  defp league?(competition) do
    c = Team.fold(competition)
    String.contains?(c, "brasileir") or String.contains?(c, "serie")
  end

  defp round_number(round) do
    case Integer.parse(round) do
      {n, _} -> n
      :error -> 0
    end
  end

  defp contains(ps, _field, nil), do: ps

  defp contains(ps, field, term) do
    term = Team.fold(term)
    Enum.filter(ps, &String.contains?(Team.fold(Map.get(&1, field) || ""), term))
  end

  defp position(ps, nil), do: ps

  defp position(ps, pos) do
    pos = Team.fold(pos)
    Enum.filter(ps, &(Team.fold(&1.position || "") == pos))
  end

  defp min_overall(ps, nil), do: ps
  defp min_overall(ps, min), do: Enum.filter(ps, &((&1.overall || 0) >= min))

  defp pct(_part, 0), do: 0.0
  defp pct(part, n), do: Float.round(part / n * 100, 1)
end
