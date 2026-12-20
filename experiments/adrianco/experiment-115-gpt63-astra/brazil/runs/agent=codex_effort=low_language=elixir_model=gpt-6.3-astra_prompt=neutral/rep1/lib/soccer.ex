defmodule Soccer do
  @rivals [
    ~w(flamengo fluminense vasco botafogo),
    ["palmeiras", "corinthians", "santos", "sao paulo"],
    ["atletico mg", "cruzeiro"],
    ~w(gremio internacional),
    ~w(bahia vitoria),
    ~w(ceara fortaleza),
    ["atletico pr", "coritiba"],
    ["sport", "nautico", "santa cruz"]
  ]
  defp eq(_, nil), do: true
  defp eq(x, y), do: x == y
  defp norm(nil, _), do: nil
  defp norm(s, f), do: f.(s)

  defp page(rows, q),
    do: %{total: length(rows), items: Enum.slice(rows, q["offset"] || 0, q["limit"] || 25)}

  def query(d, "players", q) do
    name = Data.fold(q["name"] || "")
    club = Data.team(q["club"] || "")
    country = norm(q["nationality"], &Data.fold/1)
    pos = String.upcase(q["position"] || "")

    rows =
      for {n, c, p} <- d.players,
          String.contains?(n, name),
          String.contains?(c, club),
          eq(Data.fold(p["Nationality"]), country),
          pos == "" or p["Position"] == pos or
            (pos == "FORWARD" and p["Position"] in ~w(ST CF LW RW LF RF LS RS)),
          do: p

    records =
      if q["include_record"] do
        query(d, "standings", Map.merge(q, %{"offset" => 0, "limit" => 100_000})).items
        |> Enum.group_by(& &1.team)
      end

    rows
    |> Enum.sort_by(&Data.number(&1["Overall"]), :desc)
    |> page(q)
    |> Map.update!(:items, fn ps ->
      Enum.map(ps, fn p ->
        item =
          if q["details"],
            do: p,
            else: Map.take(p, ~w(ID Name Age Nationality Overall Potential Club Position))

        if q["include_record"] && p["Club"] != "",
          do:
            Map.put(
              item,
              "club_record",
              Map.get(records, Data.team(p["Club"]), [])
            ),
          else: item
      end)
    end)
  end

  def query(d, tool, q) do
    t = norm(q["team"], &Data.team/1)
    o = norm(q["opponent"], &Data.team/1)
    comp = norm(q["competition"], &Data.competition/1)
    first = norm(q["from"], &Data.date/1)
    last = norm(q["to"], &Data.date/1)
    venue = q["venue"]

    rows =
      for m <- Map.fetch!(d.sources, q["source"] || "merged"),
          eq(m.competition, comp),
          eq(m.season, q["season"]),
          eq(m.stage, q["stage"]),
          eq(m.round, q["round"]),
          !first or (m.date != nil and m.date >= first),
          !last or (m.date != nil and m.date <= last),
          (venue != "away" and eq(m.home, t) and eq(m.away, o)) or
            (venue != "home" and eq(m.away, t) and eq(m.home, o)),
          !q["derby"] or Enum.any?(@rivals, &(m.home in &1 and m.away in &1)),
          do: m

    played = Enum.filter(rows, &(is_integer(&1.home_goal) and is_integer(&1.away_goal)))

    case tool do
      "matches" ->
        games =
          case q["sort"] do
            "margin" -> Enum.sort_by(played, &{abs(&1.home_goal - &1.away_goal), &1.date}, :desc)
            "oldest" -> Enum.sort_by(rows, &(&1.date || "9999"))
            _ -> Enum.sort_by(rows, &(&1.date || ""), :desc)
          end

        page(games, q)
        |> Map.update!(:items, fn ms ->
          if q["details"], do: ms, else: Enum.map(ms, &Map.delete(&1, :raw))
        end)

      "standings" ->
        page(table(played, t, venue, q["sort"]), q)

      "statistics" ->
        groups =
          case q["group_by"] do
            "season" -> Enum.group_by(rows, &(&1.season || "unknown"))
            "competition" -> Enum.group_by(rows, & &1.competition)
            _ -> %{"all" => rows}
          end

        for {key, ms} <- groups, into: %{} do
          games = Enum.filter(ms, &(is_integer(&1.home_goal) and is_integer(&1.away_goal)))
          n = length(games)
          goals = Enum.sum_by(games, &(&1.home_goal + &1.away_goal))

          {key,
           %{
             fixtures: length(ms),
             played: n,
             goals: goals,
             average_goals: ratio(goals, n),
             home_win_percent: ratio(100 * Enum.count(games, &(&1.home_goal > &1.away_goal)), n),
             records: if(t, do: table(games, t, venue, nil), else: [])
           }}
        end
    end
  end

  defp ratio(_, 0), do: nil
  defp ratio(x, n), do: Float.round(x / n, 3)

  defp table(games, t, venue, sort) do
    sides =
      for m <- games,
          {side, team, g, a} <- [
            {"home", m.home, m.home_goal, m.away_goal},
            {"away", m.away, m.away_goal, m.home_goal}
          ],
          eq(team, t),
          eq(side, venue),
          do: {team, g, a}

    sides
    |> Enum.group_by(&elem(&1, 0))
    |> Enum.map(fn {team, ms} ->
      n = length(ms)
      w = Enum.count(ms, fn {_, g, a} -> g > a end)
      d = Enum.count(ms, fn {_, g, a} -> g == a end)
      gf = Enum.sum_by(ms, &elem(&1, 1))
      ga = Enum.sum_by(ms, &elem(&1, 2))

      %{
        team: team,
        played: n,
        wins: w,
        draws: d,
        losses: n - w - d,
        goals_for: gf,
        goals_against: ga,
        goal_difference: gf - ga,
        points: 3 * w + d,
        win_percent: ratio(100 * w, n)
      }
    end)
    |> Enum.sort_by(fn r ->
      primary =
        case sort do
          "goals" -> r.goals_for
          "win_rate" -> r.win_percent
          _ -> r.points
        end

      {-primary, -r.points, -r.wins, -r.goal_difference, -r.goals_for, r.team}
    end)
  end
end
