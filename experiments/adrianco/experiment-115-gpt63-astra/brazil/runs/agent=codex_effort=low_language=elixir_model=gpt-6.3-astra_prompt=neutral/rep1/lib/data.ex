defmodule Data do
  def fold(s),
    do:
      s
      |> String.normalize(:nfd)
      |> String.downcase()
      |> String.replace(~r/\p{Mn}/u, "")
      |> String.trim()

  def team(s) do
    k =
      fold(s)
      |> String.replace(~r/\s*-\s*([a-z]{2})$/, " \\1")
      |> String.replace(~r/^(clube de regatas |sociedade esportiva |sport club |ec |fc )/, "")

    case k do
      "atletico mg" ->
        k

      "atletico go" ->
        k

      "atletico pr" ->
        k

      "america rn" ->
        k

      _ ->
        k =
          String.replace(
            k,
            ~r/ (ac|al|am|ap|ba|ce|df|es|go|ma|mg|ms|mt|pa|pb|pe|pi|pr|rj|rn|ro|rr|rs|sc|se|sp|to)$/,
            ""
          )
          |> String.replace(~r/ (fc|ec|esporte clube|futebol clube|paulista|\(bra\)|-bra)$/, "")

        Map.get(
          %{
            "athletico" => "atletico pr",
            "athletico paranaense" => "atletico pr",
            "atletico paranaense" => "atletico pr",
            "atletico mineiro" => "atletico mg",
            "atletico goianiense" => "atletico go",
            "america mineiro" => "america",
            "vasco da gama" => "vasco",
            "red bull bragantino" => "bragantino",
            "sport recife" => "sport",
            "do flamengo" => "flamengo",
            "gremio foot-ball porto alegrense" => "gremio",
            "botafogo de futebol e regatas" => "botafogo"
          },
          k,
          k
        )
    end
  end

  def competition(s) do
    case fold(s) do
      x when x in ["serie a", "brasileirao", "campeonato brasileiro", "brasileirao serie a"] ->
        "Brasileirão"

      x when x in ["libertadores", "copa libertadores"] ->
        "Libertadores"

      "serie b" ->
        "Serie B"

      "serie c" ->
        "Serie C"

      "copa do brasil" ->
        "Copa do Brasil"

      x ->
        x
    end
  end

  def number(s) do
    case Integer.parse(s) do
      {n, _} -> n
      _ -> nil
    end
  end

  def date("NA"), do: nil

  def date(<<d::binary-size(2), "/", m::binary-size(2), "/", y::binary>>),
    do: y <> "-" <> m <> "-" <> d

  def date(s), do: String.slice(s, 0, 10)

  # All supplied CSV records occupy one physical line.
  defp fields(line) do
    line = String.trim_trailing(line)

    if String.contains?(line, "\"") do
      for [_, v] <- Regex.scan(~r/(?:^|,)("(?:[^"]|"")*"|[^,]*)/, line),
          do: String.trim(v, "\"") |> String.replace("\"\"", "\"")
    else
      String.split(line, ",")
    end
  end

  @files %{
    "league" => "Brasileirao_Matches",
    "cup" => "Brazilian_Cup_Matches",
    "libertadores" => "Libertadores_Matches",
    "historical" => "novo_campeonato_brasileiro",
    "extended" => "BR-Football-Dataset",
    "players" => "fifa_data"
  }
  defp rows(root, id) do
    [header | lines] =
      File.read!(Path.join(root, @files[id] <> ".csv")) |> String.split("\n", trim: true)

    keys = fields(header)
    Enum.map(lines, fn line -> Map.new(Enum.zip(keys, fields(line))) end)
  end

  def load(root \\ "data/kaggle") do
    players = for p <- rows(root, "players"), do: {fold(p["Name"]), team(p["Club"]), p}

    sources =
      for id <- Map.keys(@files) -- ["players"],
          into: %{},
          do: {id, Enum.map(rows(root, id), &match_row(id, &1))}

    base =
      sources["league"] ++
        sources["cup"] ++
        sources["libertadores"] ++ Enum.filter(sources["historical"], &(&1.season < 2012))

    # Extended data uses UTC dates and sometimes crosses midnight.
    index = Enum.group_by(base, &{&1.competition, &1.home, &1.away})

    extra =
      Enum.reject(sources["extended"], fn m ->
        (m.competition == "Brasileirão" and m.season < 2022) or
          (m.competition == "Copa do Brasil" and m.date < "2021-04-01")
      end)

    merged =
      Enum.reduce(extra, index, fn m, acc ->
        key = {m.competition, m.home, m.away}

        Map.update(acc, key, [m], fn games ->
          case Enum.find_index(games, fn g ->
                 g.date &&
                   (abs(Date.diff(Date.from_iso8601!(g.date), Date.from_iso8601!(m.date))) <= 1 or
                      (g.competition == "Brasileirão" and g.season == m.season))
               end) do
            nil ->
              [m | games]

            i ->
              List.update_at(games, i, fn g ->
                if g.home_goal == nil,
                  do: %{g | home_goal: m.home_goal, away_goal: m.away_goal},
                  else: g
              end)
          end
        end)
      end)
      |> Map.values()
      |> List.flatten()

    %{players: players, sources: Map.put(sources, "merged", merged)}
  end

  defp match_row(id, r) do
    date = date(r["date"] || r["Data"] || r["datetime"])
    season = number(r["season"] || r["Ano"] || date)
    round = r["round"] || r["Rodada"]

    comp =
      case id do
        "cup" -> "Copa do Brasil"
        "libertadores" -> "Libertadores"
        "extended" -> competition(r["tournament"])
        _ -> "Brasileirão"
      end

    final =
      case season do
        2012 -> "6"
        2016 -> "7"
        _ -> "8"
      end

    stage =
      cond do
        id == "cup" and round == final ->
          "final"

        comp == "Copa do Brasil" and
            date in ~w(2021-12-12 2021-12-16 2021-12-15 2022-10-12 2022-10-13 2022-10-19 2022-10-20 2023-09-17 2023-09-24) ->
          "final"

        true ->
          r["stage"] || round
      end

    %{
      source: id,
      date: date,
      season: season,
      competition: comp,
      round: round,
      stage: stage,
      home: team(r["home_team"] || r["home"] || r["Equipe_mandante"]),
      away: team(r["away_team"] || r["away"] || r["Equipe_visitante"]),
      home_goal: number(r["home_goal"] || r["Gols_mandante"]),
      away_goal: number(r["away_goal"] || r["Gols_visitante"]),
      raw: r
    }
  end
end
