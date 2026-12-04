defmodule Soccer.Data do
  @moduledoc "Loads the local datasets and links fixture and player records by canonical club key."

  @league "Brasileirão Série A"
  @cup "Copa do Brasil"
  @libertadores "Copa Libertadores"
  @extended "BR-Football-Dataset.csv"
  @league_source "Brasileirao_Matches.csv"

  @sources [
    {@league_source, @league},
    {"Brazilian_Cup_Matches.csv", @cup},
    {"Libertadores_Matches.csv", @libertadores},
    {"novo_campeonato_brasileiro.csv", @league},
    {@extended, nil}
  ]

  @aliases %{
    "flamengo" => ["flamengo rj", "clube de regatas do flamengo", "cr flamengo"],
    "fluminense" => ["fluminense rj", "fluminense fc", "fluminense football club"],
    "palmeiras" => ["palmeiras sp", "se palmeiras", "sociedade esportiva palmeiras"],
    "corinthians" => [
      "corinthians sp",
      "sc corinthians",
      "sport club corinthians paulista",
      "corinthians paulista"
    ],
    "sao paulo" => ["sao paulo sp", "sao paulo fc", "sao paulo futebol clube"],
    "vasco" => ["vasco rj", "vasco da gama", "vasco da gama rj", "cr vasco da gama"],
    "gremio" => ["gremio rs", "gremio fbpa", "gremio foot ball porto alegrense"],
    "internacional" => ["internacional rs", "sc internacional", "sport club internacional"],
    "santos" => ["santos sp", "santos fc", "santos futebol clube"],
    "botafogo" => ["botafogo rj", "botafogo de futebol e regatas"],
    "athletico paranaense" => [
      "atletico pr",
      "athletico pr",
      "athletico",
      "atletico paranaense",
      "atletico paranaense pr",
      "athletico paranaense pr"
    ],
    "atletico mineiro" => ["atletico mg", "atletico mineiro mg", "clube atletico mineiro"],
    "atletico goianiense" => ["atletico go", "atletico goianiense go"],
    "atletico acreano" => ["atletico ac", "atletico acreano ac"],
    "atletico alagoinhas" => ["atletico ba", "atletico alagoinhas ba"],
    "america rn" => ["america de natal rn", "america fc natal"],
    "sport" => ["sport pe", "sport recife", "sport club do recife"],
    "fortaleza" => ["fortaleza ce", "fortaleza ec", "fortaleza fc", "fortaleza esporte clube"],
    "bahia" => ["bahia ba", "ec bahia", "esporte clube bahia"],
    "vitoria" => ["vitoria ba", "ec vitoria", "vitoria ec"],
    "nautico" => ["nautico pe", "nautico capibaribe"],
    "guarani" => ["guarani sp"],
    "bragantino" => ["red bull bragantino", "red bull bragantino sp", "bragantino sp"],
    "portuguesa" => ["portuguesa sp", "portuguesa desportos"],
    "parana" => ["parana pr", "ca parana"],
    "barueri" => ["gremio barueri sp", "gremio prudente", "gremio prudente sp"],
    "csa" => ["csa al", "cs alagoano"],
    "remo" => ["remo pa", "clube do remo"],
    "juventude" => ["ec juventude", "esporte clube juventude"],
    "santa cruz" => ["santa cruz fc", "santa cruz futebol clube"],
    "cruzeiro" => ["cruzeiro esporte clube", "cruzeiro ec"],
    "america mg" => ["america mineiro", "america futebol clube mg"],
    "flamengo pi" => ["flamengo do piaui pi"],
    "boavista" => [
      "boavista rj",
      "boavista sc saquarema",
      "boavista sport club antigo esporte clube barreira rj"
    ]
  }
  @simple_states ~w(avai:sc ceara:ce chapecoense:sc coritiba:pr criciuma:sc cruzeiro:mg
    cuiaba:mt figueirense:sc goias:go joinville:sc juventude:rs ponte_preta:sp santa_cruz:pe
    brasiliense:df paysandu:pa santo_andre:sp sao_caetano:sp abc:rn crb:al tombense:mg
    vila_nova:go anapolina:go aparecidense:go brusque:sc cabofriense:rj caldense:mg
    castanhal:pa caxias:rs ceilandia:df cianorte:pr coruripe:al ferroviaria:sp
    friburguense:rj goianesia:go guaratingueta:sp humaita:ac icasa:ce ipatinga:mg
    itabaiana:se ituano:sp jacuipense:ba juazeirense:ba lagarto:se londrina:pr
    luverdense:mt madureira:rj manaus:am marcilio_dias:sc maringa:pr mirassol:sp
    mixto:mt mogi_mirim:sp murici:al nova_iguacu:rj novo_hamburgo:rs oeste:sp
    palmas:to parnahyba:pi resende:rj salgueiro:pe sampaio_correa:ma sao_bento:sp
    sao_bernardo:sp sao_luiz:rs serra:es tocantinopolis:to treze:pb tuna_luso:pa
    tupi:mg urt:mg uberlandia:mg volta_redonda:rj)
  @names Map.merge(
           Map.new(for {key, names} <- @aliases, name <- names, do: {name, key}),
           Map.new(@simple_states, fn pair ->
             [name, state] = String.split(pair, ":")
             name = String.replace(name, "_", " ")
             {name <> " " <> state, name}
           end)
         )

  def load(directory) do
    raw =
      Map.new(@sources, fn {file, competition} ->
        matches =
          directory |> Path.join(file) |> read_csv() |> Enum.map(&match(&1, file, competition))

        {file, link_teams(matches)}
      end)

    players = directory |> Path.join("fifa_data.csv") |> read_csv() |> Enum.map(&player/1)

    matches =
      @sources
      |> Enum.flat_map(fn {file, _} -> raw[file] end)
      |> merge_matches()
      |> reconcile_league_schedule(raw[@league_source])

    %{
      matches: matches,
      raw: raw,
      players: players,
      clubs:
        matches
        |> Enum.reject(&(&1.competition == @libertadores))
        |> Enum.flat_map(&[&1.home_key, &1.away_key])
        |> MapSet.new()
    }
  end

  def normalize(value) when is_binary(value) do
    value
    |> String.normalize(:nfd)
    |> String.replace(~r/\p{M}/u, "")
    |> String.downcase()
    |> String.replace(~r/[^\p{L}\p{N}]+/u, " ")
    |> String.trim()
  end

  def normalize(nil), do: ""
  def team_key(name), do: then(normalize(name), &Map.get(@names, &1, &1))

  def competition(name) do
    case normalize(name) do
      name
      when name in [
             "brasileirao",
             "serie a",
             "brasileirao serie a",
             "campeonato brasileiro",
             "campeonato brasileiro serie a"
           ] ->
        @league

      name when name in ["copa do brasil", "brazilian cup"] ->
        @cup

      name when name in ["libertadores", "copa libertadores", "copa libertadores da america"] ->
        @libertadores

      name when name in ["serie b", "brasileirao serie b"] ->
        "Brasileirão Série B"

      name when name in ["serie c", "brasileirao serie c"] ->
        "Brasileirão Série C"

      _ ->
        name
    end
  end

  def date(value) when is_binary(value) do
    case String.split(value, ~r/[ T]/, parts: 2) do
      [<<d::binary-size(2), "/", m::binary-size(2), "/", y::binary-size(4)>> | _] ->
        iso_date(y <> "-" <> m <> "-" <> d)

      [iso | _] ->
        iso_date(iso)
    end
  end

  def date(nil), do: nil

  defp iso_date(iso) do
    case Date.from_iso8601(iso) do
      {:ok, date} -> date
      {:error, _} -> nil
    end
  end

  defp read_csv(path) do
    [header | rows] = path |> File.stream!() |> Stream.map(&csv_fields/1) |> Enum.to_list()

    Enum.map(rows, fn row ->
      if length(row) != length(header), do: raise(ArgumentError, "Invalid CSV record in #{path}")
      Map.new(Enum.zip(header, row))
    end)
  end

  defp csv_fields(line) do
    line =
      line
      |> String.trim_leading("\uFEFF")
      |> String.trim_trailing("\n")
      |> String.trim_trailing("\r")

    ~r/(?:"((?:[^"]|"")*)"|([^,"]*)),/
    |> Regex.scan(line <> ",", capture: :all_but_first)
    |> Enum.map(fn
      [quoted, plain] -> String.replace(quoted <> plain, "\"\"", "\"")
      [quoted] -> String.replace(quoted, "\"\"", "\"")
    end)
  end

  defp number(value) when value in [nil, "", "NA", "-"], do: nil

  defp number(value) do
    case Integer.parse(value) do
      {n, rest} when rest in ["", ".0"] -> n
      _ -> nil
    end
  end

  defp link_teams(matches) do
    keys =
      matches
      |> Enum.flat_map(&[&1.home_team, &1.away_team])
      |> Enum.uniq()
      |> Map.new(&{&1, team_key(&1)})

    Enum.map(matches, fn match ->
      Map.merge(match, %{home_key: keys[match.home_team], away_key: keys[match.away_team]})
    end)
  end

  defp match(row, file, competition) do
    competition = competition || competition(row["tournament"])
    datetime = row["datetime"] || row["Data"] || row["date"]
    date = date(datetime)
    season = number(row["season"] || row["Ano"]) || inferred_season(date, competition)
    round = number(row["round"] || row["Rodada"])
    home = row["home_team"] || row["Equipe_mandante"] || row["home"]
    away = row["away_team"] || row["Equipe_visitante"] || row["away"]

    stats =
      Map.take(
        row,
        ~w(home_corner away_corner home_attack away_attack home_shots away_shots ht_diff at_diff ht_result at_result total_corners)
      )

    stats =
      Map.new(stats, fn {key, value} ->
        {key, if(key in ~w(ht_result at_result), do: value, else: number(value))}
      end)

    %{
      date: date && Date.to_iso8601(date),
      season: season,
      round: round,
      stage: row["stage"] || cup_stage(competition, season, round, date),
      home_team: home,
      away_team: away,
      home_goal: number(row["home_goal"] || row["Gols_mandante"]),
      away_goal: number(row["away_goal"] || row["Gols_visitante"]),
      competition: competition,
      time: row["time"] || (date && String.split(datetime, " ") |> Enum.at(1)),
      home_state: row["home_team_state"] || row["Mandante_UF"],
      away_state: row["away_team_state"] || row["Visitante_UF"],
      stadium: row["Arena"],
      source_id: row["ID"],
      statistics: stats,
      sources: [file]
    }
  end

  defp inferred_season(%Date{year: 2021, month: month}, competition)
       when month <= 2 and competition in [@league, "Brasileirão Série B"],
       do: 2020

  defp inferred_season(date, _), do: date && date.year

  defp cup_stage(@cup, season, round, _) when is_integer(round) do
    final = %{2012 => 6, 2016 => 7, 2021 => 7}[season] || 8
    %{0 => "final", 1 => "semifinals", 2 => "quarterfinals", 3 => "round of 16"}[final - round]
  end

  # Date windows for the later knockout rounds recorded only in the extended file.
  defp cup_stage(@cup, season, nil, %Date{} = date) when season in 2021..2023 do
    {quarterfinals, semifinals, final} =
      %{
        2021 => {"2021-08-25", "2021-10-20", "2021-12-12"},
        2022 => {"2022-07-27", "2022-08-24", "2022-10-12"},
        2023 => {"2023-07-04", "2023-07-25", "2023-09-17"}
      }[season]

    iso = Date.to_iso8601(date)

    cond do
      iso >= final -> "final"
      iso >= semifinals -> "semifinals"
      iso >= quarterfinals -> "quarterfinals"
      true -> nil
    end
  end

  defp cup_stage(_, _, _, _), do: nil

  defp merge_matches(matches) do
    matches
    |> Enum.group_by(&{&1.competition, &1.home_key, &1.away_key})
    |> Enum.flat_map(fn {_, fixtures} ->
      Enum.reduce(fixtures, [], fn fixture, combined ->
        case Enum.split_while(combined, &(not same_fixture?(&1, fixture))) do
          {_, []} -> [fixture | combined]
          {before, [match | after_matches]} -> [merge(match, fixture) | before ++ after_matches]
        end
      end)
    end)
    |> Enum.sort_by(
      &{&1.date || "", &1.time || "", &1.competition, &1.home_key, &1.away_key},
      :desc
    )
  end

  defp same_fixture?(left, right) do
    same_league_round =
      left.competition == @league and left.season == right.season and
        ((is_integer(left.season) and left.season >= 2006) or
           (left.round != nil and left.round == right.round))

    same_league_round or
      (hd(right.sources) not in left.sources and same_dated_fixture?(left, right))
  end

  defp same_dated_fixture?(%{date: nil}, _), do: false
  defp same_dated_fixture?(_, %{date: nil}), do: false

  defp same_dated_fixture?(left, right) do
    left.date == right.date or
      (left.home_goal != nil and left.home_goal == right.home_goal and
         left.away_goal == right.away_goal and
         abs(Date.diff(date(left.date), date(right.date))) == 1)
  end

  defp reconcile_league_schedule(matches, schedule) do
    full_seasons =
      schedule
      |> Enum.frequencies_by(& &1.season)
      |> Map.filter(fn {_, count} -> count == 380 end)

    Enum.reject(matches, fn match ->
      match.competition == @league and Map.has_key?(full_seasons, match.season) and
        match.sources == [@extended]
    end)
  end

  defp merge(left, right) do
    rescheduled =
      is_nil(left.home_goal) and is_integer(right.home_goal) and
        (is_nil(left.date) or
           (right.date && abs(Date.diff(date(left.date), date(right.date))) > 1))

    Map.merge(left, right, fn
      :sources, a, b -> Enum.uniq(a ++ b)
      :statistics, a, b -> Map.merge(b, a)
      key, _, b when rescheduled and key in [:date, :time] -> b
      _, a, b -> a || b
    end)
  end

  defp player(row) do
    skills =
      Map.take(
        row,
        ~w(Crossing Finishing HeadingAccuracy ShortPassing Volleys Dribbling Curve
      FKAccuracy LongPassing BallControl Acceleration SprintSpeed Agility Reactions Balance ShotPower
      Jumping Stamina Strength LongShots Aggression Interceptions Positioning Vision Penalties Composure
      Marking StandingTackle SlidingTackle GKDiving GKHandling GKKicking GKPositioning GKReflexes)
      )

    %{
      id: number(row["ID"]),
      name: row["Name"],
      age: number(row["Age"]),
      nationality: row["Nationality"],
      club: row["Club"],
      club_key: team_key(row["Club"]),
      position: row["Position"],
      overall: number(row["Overall"]),
      potential: number(row["Potential"]),
      jersey_number: number(row["Jersey Number"]),
      height: row["Height"],
      weight: row["Weight"],
      preferred_foot: row["Preferred Foot"],
      skills: Map.new(skills, fn {k, v} -> {k, number(v)} end)
    }
  end
end
