defmodule Soccer.Data do
  @moduledoc "Loads CSV snapshots and relates matches and players through normalized team IDs."

  @files %{
    league: "Brasileirao_Matches.csv",
    cup: "Brazilian_Cup_Matches.csv",
    libertadores: "Libertadores_Matches.csv",
    extended: "BR-Football-Dataset.csv",
    historical: "novo_campeonato_brasileiro.csv",
    fifa: "fifa_data.csv"
  }

  @aliases %{
    "sport club corinthians paulista" => "corinthians",
    "corinthians paulista" => "corinthians",
    "sociedade esportiva palmeiras" => "palmeiras",
    "clube de regatas do flamengo" => "flamengo",
    "fluminense football club" => "fluminense",
    "sao paulo futebol clube" => "sao paulo",
    "sao paulo fc" => "sao paulo",
    "santos fc" => "santos",
    "santos futebol clube" => "santos",
    "vasco da gama" => "vasco",
    "club de regatas vasco da gama" => "vasco",
    "sport club do recife" => "sport",
    "sport recife" => "sport",
    "sport club internacional" => "internacional",
    "gremio fbpa" => "gremio",
    "ceara sporting club" => "ceara",
    "fortaleza fc" => "fortaleza",
    "ec bahia" => "bahia",
    "esporte clube bahia" => "bahia",
    "ec juventude" => "juventude",
    "santa cruz fc" => "santa cruz",
    "nautico capibaribe" => "nautico",
    "portuguesa desportos" => "portuguesa",
    "esporte clube juventude" => "juventude",
    "fortaleza esporte clube" => "fortaleza",
    "athletico" => "athletico pr",
    "atletico pr" => "athletico pr",
    "athletico paranaense" => "athletico pr",
    "atletico paranaense" => "athletico pr",
    "club athletico paranaense" => "athletico pr",
    "atletico mineiro" => "atletico mg",
    "clube atletico mineiro" => "atletico mg",
    "atletico goianiense" => "atletico go",
    "america fc minas gerais" => "america mg",
    "america fc natal" => "america rn",
    "flamengo do piaui pi" => "flamengo pi",
    "botafogo rj" => "botafogo",
    "botafogo de futebol e regatas" => "botafogo",
    "red bull bragantino" => "bragantino",
    "rb bragantino" => "bragantino",
    "boavista sport club antigo esporte clube barreira" => "boavista"
  }
  @regional ~w(america atletico athletic botafogo)
  @regional_suffixes ["flamengo pi", "santos ap", "nacional am"]
  @states ~w(ac al ap am ba ce df es go ma mt ms mg pa pb pr pe pi rj rn rs ro rr sc sp se to)
  @state_suffix Regex.compile!("\\s+(?:" <> Enum.join(@states, "|") <> ")$")

  def key(value) do
    (value || "")
    |> String.normalize(:nfd)
    |> String.replace(~r/\p{M}/u, "")
    |> String.downcase()
    |> String.replace(~r/[^\p{L}\p{N}]+/u, " ")
    |> String.trim()
  end

  def team(value) do
    name = key(value)

    stripped =
      if name in @regional_suffixes or
           regional?(name) do
        name
      else
        Regex.replace(@state_suffix, name, "")
      end

    Map.get(@aliases, name, Map.get(@aliases, stripped, stripped))
  end

  defp regional?(name) do
    case String.split(name, " ", parts: 2) do
      [base, state] -> base in @regional and state in @states
      _ -> false
    end
  end

  def competition(value) do
    case key(value) do
      name
      when name in ["brasileirao", "brasileirao serie a", "serie a", "campeonato brasileiro"] ->
        "Brasileirão Série A"

      name when name in ["libertadores", "copa libertadores"] ->
        "Copa Libertadores"

      "copa do brasil" ->
        "Copa do Brasil"

      "serie b" ->
        "Série B"

      "serie c" ->
        "Série C"

      _ ->
        value
    end
  end

  def date(<<day::binary-size(2), "/", month::binary-size(2), "/", year::binary-size(4)>>),
    do: date(year <> "-" <> month <> "-" <> day)

  def date(<<iso::binary-size(10), _::binary>>) do
    case Date.from_iso8601(iso) do
      {:ok, date} -> date
      _ -> nil
    end
  end

  def date(_), do: nil

  defp number(value) when is_binary(value) do
    case Integer.parse(value) do
      {n, tail} when tail in ["", ".0"] -> n
      _ -> nil
    end
  end

  defp number(_), do: nil

  def load(directory) do
    raw =
      Map.new(@files, fn {source, filename} ->
        rows = directory |> Path.join(filename) |> read_csv!()

        records =
          rows
          |> Enum.with_index(1)
          |> Enum.map(fn {row, index} ->
            if source == :fifa, do: player(row), else: match(source, filename, index, row)
          end)

        {filename, records}
      end)

    official =
      [:historical, :league, :cup, :libertadores]
      |> Enum.flat_map(&Map.fetch!(raw, @files[&1]))
      |> Enum.group_by(&fixture_key/1)

    matches =
      raw
      |> Map.fetch!(@files.extended)
      # The dedicated Série A file supplies the fixture list for these seasons.
      |> Enum.reject(fn match ->
        match.competition == "Brasileirão Série A" and match.season in 2012..2022 and
          not Map.has_key?(official, fixture_key(match))
      end)
      |> Enum.reduce(official, fn match, fixtures ->
        Map.update(fixtures, fixture_key(match), [match], &[match | &1])
      end)
      |> Enum.flat_map(fn {_key, group} -> merge_group(group) end)
      |> Enum.sort_by(&{(&1.date && Date.to_gregorian_days(&1.date)) || 0, &1.id}, :desc)

    players = Map.fetch!(raw, @files.fifa) |> Enum.sort_by(&{-(&1.overall || 0), &1.name, &1.id})

    brazilian_clubs =
      matches
      |> Enum.reject(&(&1.competition == "Copa Libertadores"))
      |> Enum.flat_map(&[&1.home_id, &1.away_id])
      |> MapSet.new()

    %{matches: matches, players: players, sources: raw, brazilian_clubs: brazilian_clubs}
  end

  defp read_csv!(path) do
    [header | rows] =
      path
      |> File.stream!()
      |> Stream.map(&String.trim_trailing(&1, "\n"))
      |> Stream.map(&String.trim_trailing(&1, "\r"))
      |> Enum.map(&csv_fields/1)

    header = List.update_at(header, 0, &String.trim_leading(&1, "\uFEFF"))

    Enum.map(rows, fn row ->
      if length(row) != length(header), do: raise(ArgumentError, "invalid CSV row in #{path}")
      Map.new(Enum.zip(header, row))
    end)
  end

  defp csv_fields(line) do
    if String.contains?(line, ~s|"|) do
      Regex.scan(~r/(?:^|,)(?:"((?:[^"]|"")*)"|([^",]*))(?=,|$)/, line)
      |> Enum.map(fn
        [_, _, plain] -> plain
        [_, quoted] -> String.replace(quoted, ~s|""|, ~s|"|)
        [_] -> ""
      end)
    else
      String.split(line, ",")
    end
  end

  defp match_statistics(row) do
    numbers =
      ~w(home_corner away_corner home_attack away_attack home_shots away_shots total_corners ht_diff at_diff)

    results = Map.take(row, ["ht_result", "at_result"])
    Enum.reduce(numbers, results, fn key, result -> Map.put(result, key, number(row[key])) end)
  end

  defp player(row) do
    %{
      id: number(row["ID"]),
      name: row["Name"],
      name_key: key(row["Name"]),
      age: number(row["Age"]),
      nationality: row["Nationality"],
      club: row["Club"],
      club_id: team(row["Club"]),
      position: row["Position"],
      overall: number(row["Overall"]),
      potential: number(row["Potential"]),
      jersey_number: number(row["Jersey Number"]),
      height: row["Height"],
      weight: row["Weight"],
      source: @files.fifa,
      attributes: Map.drop(row, ["", "ID", "Name", "Age", "Nationality", "Club"])
    }
  end

  defp match(source, filename, index, row) do
    {home, away, home_goal, away_goal, timestamp, season, comp} =
      case source do
        :historical ->
          {row["Equipe_mandante"], row["Equipe_visitante"], row["Gols_mandante"],
           row["Gols_visitante"], row["Data"], row["Ano"], "Serie A"}

        :extended ->
          {row["home"], row["away"], row["home_goal"], row["away_goal"],
           row["date"] <> " " <> row["time"], nil, row["tournament"]}

        _ ->
          comp = %{league: "Serie A", cup: "Copa do Brasil", libertadores: "Libertadores"}[source]

          {row["home_team"], row["away_team"], row["home_goal"], row["away_goal"],
           row["datetime"], row["season"], comp}
      end

    date = date(timestamp)
    season = number(season) || inferred_season(source, comp, date)
    round = number(row["round"] || row["Rodada"])

    %{
      id: filename <> ":" <> (row["ID"] || Integer.to_string(index)),
      date: date,
      datetime: timestamp,
      season: season,
      competition: competition(comp),
      home: String.trim(home),
      away: String.trim(away),
      home_id: team(home),
      away_id: team(away),
      home_goal: number(home_goal),
      away_goal: number(away_goal),
      round: round,
      stage: stage(source, comp, season, round, date, row["stage"]),
      venue: row["Arena"],
      source: filename,
      sources: [filename],
      statistics:
        if(source == :extended,
          do: match_statistics(row)
        ),
      states: %{
        home: row["home_team_state"] || row["Mandante_UF"],
        away: row["away_team_state"] || row["Visitante_UF"]
      }
    }
  end

  defp inferred_season(:extended, comp, %Date{year: 2021, month: month}) do
    cutoff = if comp == "Copa do Brasil", do: 3, else: 2
    if month <= cutoff, do: 2020, else: 2021
  end

  defp inferred_season(:extended, _, %Date{year: year}), do: year
  defp inferred_season(_, _, _), do: nil

  @cup_finals %{
    2012 => 6,
    2013 => 8,
    2014 => 8,
    2015 => 8,
    2016 => 7,
    2017 => 8,
    2018 => 8,
    2019 => 8,
    2020 => 8
  }
  @extended_finals ~w(2021-12-12 2021-12-16 2022-10-13 2022-10-20 2023-09-17 2023-09-24)
  defp stage(:cup, _, season, round, _, _) do
    if is_integer(round) and @cup_finals[season] == round, do: "final"
  end

  defp stage(:extended, "Copa do Brasil", _, _, date, _) when not is_nil(date) do
    if Date.to_iso8601(date) in @extended_finals, do: "final"
  end

  defp stage(_, _, _, _, _, stage), do: stage

  defp fixture_key(match), do: {match.competition, match.season, match.home_id, match.away_id}

  defp merge_group(group) do
    group
    |> Enum.sort_by(fn m ->
      priority =
        Enum.find_index(
          [:historical, :league, :cup, :libertadores, :extended],
          &(@files[&1] == m.source)
        )

      {priority, m.id}
    end)
    |> Enum.reduce([], fn row, merged ->
      case Enum.split_while(merged, &(not same_fixture?(&1, row))) do
        {_, []} -> [row | merged]
        {left, [existing | right]} -> left ++ [combine(existing, row) | right]
      end
    end)
  end

  # Every Série A/B home-away pairing occurs once per season in this era.
  defp same_fixture?(a, b) do
    league_pair =
      a.competition in ["Brasileirão Série A", "Série B"] and (a.season || 0) >= 2006

    nearby_dates =
      not is_nil(a.date) and not is_nil(b.date) and abs(Date.diff(a.date, b.date)) <= 1

    league_pair or (b.source not in a.sources and nearby_dates)
  end

  defp combine(a, b) do
    score =
      if (is_nil(a.home_goal) or is_nil(a.away_goal)) and
           is_integer(b.home_goal) and is_integer(b.away_goal), do: b, else: a

    datetime =
      if a.date == b.date and byte_size(b.datetime) > byte_size(a.datetime),
        do: b.datetime,
        else: a.datetime

    %{
      a
      | home_goal: score.home_goal,
        away_goal: score.away_goal,
        datetime: datetime,
        venue: a.venue || b.venue,
        stage: a.stage || b.stage,
        round: a.round || b.round,
        statistics: a.statistics || b.statistics,
        sources: Enum.uniq(a.sources ++ b.sources)
    }
  end
end
