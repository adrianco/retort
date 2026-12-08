# Context: SoccerMcp.Loader — reads the six Kaggle CSV files from a data
# directory and produces normalized match and player records.
#   Matches: %{competition, season, date, round, stage, home, away,
#             home_goals, away_goals}   (home/away are Team keys)
#   Players: %{name, age, nationality, overall, potential, club, position,
#             jersey, value}
# Rows with unparseable dates or missing goals are dropped. Matches present in
# several files (e.g. Brasileirão 2012–2019 appears in two files) are
# de-duplicated by date + home + away, keeping the first occurrence.
# Used by: SoccerMcp.Store. Tests: test/soccer_mcp/loader_test.exs.

defmodule SoccerMcp.Loader do
  @moduledoc "Loads and normalizes the Brazilian soccer datasets."

  alias SoccerMcp.{CSV, Team}

  @match_files [
    {"Brasileirao_Matches.csv", :brasileirao},
    {"novo_campeonato_brasileiro.csv", :historical},
    {"Brazilian_Cup_Matches.csv", :cup},
    {"Libertadores_Matches.csv", :libertadores},
    {"BR-Football-Dataset.csv", :br_football}
  ]

  @player_file "fifa_data.csv"

  @doc "Loads all datasets from `dir`. Returns {:ok, %{matches, players}} or {:error, reason}."
  @spec load_dir(Path.t()) :: {:ok, %{matches: [map()], players: [map()]}} | {:error, term()}
  def load_dir(dir) do
    with {:ok, match_lists} <- read_all(dir, @match_files),
         {:ok, player_text} <- read(dir, @player_file) do
      matches = match_lists |> Enum.concat() |> dedupe()

      {:ok, %{matches: matches, players: parse_players(player_text)}}
    end
  end

  # Same match in two files: the dataset dates some matches a day or two apart
  # between sources, so duplicates are matched on competition + home + away with
  # a date window rather than on exact date.
  @dedupe_days 7

  @doc "Removes repeated matches, keeping the first occurrence."
  @spec dedupe([map()]) :: [map()]
  def dedupe(matches) do
    {kept, _index} =
      Enum.reduce(matches, {[], %{}}, fn m, {kept, index} ->
        key = {m.competition, m.home, m.away}
        dates = Map.get(index, key, [])

        if Enum.any?(dates, &(abs(Date.diff(&1, m.date)) <= @dedupe_days)) do
          {kept, index}
        else
          {[m | kept], Map.put(index, key, [m.date | dates])}
        end
      end)

    Enum.reverse(kept)
  end

  @doc "Parses match CSV text of the given source kind into normalized match maps."
  @spec parse_matches(atom(), binary()) :: [map()]
  def parse_matches(kind, text) do
    text
    |> CSV.parse_maps()
    |> Enum.map(&row_to_match(kind, &1))
    |> Enum.reject(&is_nil/1)
  end

  @doc "Parses FIFA player CSV text into normalized player maps."
  @spec parse_players(binary()) :: [map()]
  def parse_players(text) do
    text
    |> CSV.parse_maps()
    |> Enum.map(fn r ->
      %{
        name: blank_to_nil(r["Name"]),
        age: parse_int(r["Age"]),
        nationality: blank_to_nil(r["Nationality"]),
        overall: parse_int(r["Overall"]),
        potential: parse_int(r["Potential"]),
        club: blank_to_nil(r["Club"]),
        position: blank_to_nil(r["Position"]),
        jersey: parse_int(r["Jersey Number"]),
        value: blank_to_nil(r["Value"])
      }
    end)
    |> Enum.reject(&is_nil(&1.name))
  end

  @doc "Parses a date in ISO (2023-09-24, optionally with time) or Brazilian (29/03/2003) format."
  @spec parse_date(binary() | nil) :: Date.t() | nil
  def parse_date(nil), do: nil

  def parse_date(text) when is_binary(text) do
    text = String.trim(text)

    with nil <- iso_date(text),
         nil <- br_date(text) do
      nil
    end
  end

  defp iso_date(text) do
    case Regex.run(~r/^(\d{4})-(\d{2})-(\d{2})/, text, capture: :all_but_first) do
      [y, m, d] -> to_date(y, m, d)
      _ -> nil
    end
  end

  defp br_date(text) do
    case Regex.run(~r/^(\d{2})\/(\d{2})\/(\d{4})/, text, capture: :all_but_first) do
      [d, m, y] -> to_date(y, m, d)
      _ -> nil
    end
  end

  defp to_date(y, m, d) do
    case Date.new(String.to_integer(y), String.to_integer(m), String.to_integer(d)) do
      {:ok, date} -> date
      _ -> nil
    end
  end

  defp read_all(dir, files) do
    files
    |> Enum.reduce_while({:ok, []}, fn {file, kind}, {:ok, acc} ->
      case read(dir, file) do
        {:ok, text} -> {:cont, {:ok, [parse_matches(kind, text) | acc]}}
        {:error, _} = error -> {:halt, error}
      end
    end)
    |> case do
      {:ok, lists} -> {:ok, Enum.reverse(lists)}
      error -> error
    end
  end

  defp read(dir, file) do
    case File.read(Path.join(dir, file)) do
      {:ok, text} -> {:ok, text}
      {:error, reason} -> {:error, {file, reason}}
    end
  end

  defp row_to_match(:brasileirao, r),
    do:
      build(
        r["datetime"],
        "Brasileirao",
        r["season"],
        r["round"],
        nil,
        r["home_team"],
        r["away_team"],
        r["home_goal"],
        r["away_goal"]
      )

  defp row_to_match(:historical, r),
    do:
      build(
        r["Data"],
        "Brasileirao",
        r["Ano"],
        r["Rodada"],
        nil,
        r["Equipe_mandante"],
        r["Equipe_visitante"],
        r["Gols_mandante"],
        r["Gols_visitante"]
      )

  defp row_to_match(:cup, r),
    do:
      build(
        r["datetime"],
        "Copa do Brasil",
        r["season"],
        r["round"],
        nil,
        r["home_team"],
        r["away_team"],
        r["home_goal"],
        r["away_goal"]
      )

  defp row_to_match(:libertadores, r),
    do:
      build(
        r["datetime"],
        "Libertadores",
        r["season"],
        nil,
        r["stage"],
        r["home_team"],
        r["away_team"],
        r["home_goal"],
        r["away_goal"]
      )

  defp row_to_match(:br_football, r),
    do:
      build(
        r["date"],
        br_competition(String.trim(r["tournament"] || "")),
        nil,
        nil,
        nil,
        r["home"],
        r["away"],
        r["home_goal"],
        r["away_goal"]
      )

  # The BR-Football file labels Brasileirão Série A as "Serie A"; map it so it
  # de-duplicates against the Brasileirão files.
  defp br_competition("Serie A"), do: "Brasileirao"
  defp br_competition(other), do: other

  defp build(date_s, competition, season_s, round, stage, home, away, hg_s, ag_s) do
    date = parse_date(date_s)
    hg = parse_number(hg_s)
    ag = parse_number(ag_s)

    if date && hg && ag && competition != "" do
      %{
        competition: competition,
        season: parse_int(season_s) || date.year,
        date: date,
        round: blank_to_nil(round),
        stage: blank_to_nil(stage),
        home: Team.key(home),
        away: Team.key(away),
        home_goals: hg,
        away_goals: ag
      }
    end
  end

  defp parse_int(nil), do: nil

  defp parse_int(text) do
    case Integer.parse(String.trim(text)) do
      {n, _} -> n
      :error -> nil
    end
  end

  # Goals appear as "2", "2.0" or "2" with quotes; accept any numeric text.
  defp parse_number(nil), do: nil

  defp parse_number(text) do
    case Float.parse(String.trim(text)) do
      {f, _} -> trunc(f)
      :error -> nil
    end
  end

  defp blank_to_nil(nil), do: nil

  defp blank_to_nil(text) do
    case String.trim(text) do
      "" -> nil
      trimmed -> trimmed
    end
  end
end
