defmodule SoccerTest do
  use ExUnit.Case, async: true
  alias Soccer.{Data, MCP}

  setup_all do
    %{data: Data.load(Path.expand("../data/kaggle", __DIR__))}
  end

  defp request(data, method, params \\ %{}) do
    MCP.handle(JSON.encode!(%{jsonrpc: "2.0", id: 1, method: method, params: params}), data)
  end

  defp call(data, name, args \\ %{}) do
    response = request(data, "tools/call", %{name: name, arguments: args})

    assert %{result: %{structuredContent: result, content: [%{type: "text", text: text}]}} =
             response

    assert JSON.decode!(text) == result |> JSON.encode!() |> JSON.decode!()
    result
  end

  test "given an MCP client, it can initialize, discover schemas and issue tool calls", %{
    data: data
  } do
    assert %{result: %{protocolVersion: "2024-11-05", capabilities: %{tools: %{}}}} =
             request(data, "initialize", %{protocolVersion: "2024-11-05"})

    assert %{result: %{protocolVersion: "2025-11-25"}} =
             request(data, "initialize", %{protocolVersion: "unknown"})

    assert MCP.handle(~s({"jsonrpc":"2.0","method":"notifications/initialized"}), data) == nil
    assert %{result: %{tools: tools}} = request(data, "tools/list")

    assert Enum.any?(
             tools,
             &(&1.name == "head_to_head" and &1.inputSchema.required == ~w(team opponent))
           )

    assert %{result: %{}} = request(data, "ping")
    assert %{error: %{code: -32700}} = MCP.handle("bad JSON", data)
    assert %{error: %{code: -32601}} = request(data, "unexpected")

    assert %{result: %{isError: true}} =
             request(data, "tools/call", %{
               name: "find_matches",
               arguments: %{"date_from" => "2023-02-29"}
             })

    assert %{result: %{isError: true}} =
             request(data, "tools/call", %{
               name: "find_matches",
               arguments: %{"opponent" => "Santos"}
             })
  end

  test "given all supplied files, each can be queried at its original row count", %{data: data} do
    assert call(data, "dataset_coverage").sources == %{
             "Brasileirao_Matches.csv" => 4180,
             "Brazilian_Cup_Matches.csv" => 1337,
             "Libertadores_Matches.csv" => 1255,
             "BR-Football-Dataset.csv" => 10_296,
             "novo_campeonato_brasileiro.csv" => 6886,
             "fifa_data.csv" => 18_207
           }

    for {source, matches} <- data.raw do
      result = call(data, "find_matches", %{"source" => source, "limit" => 1})
      assert result.total == length(matches)
      assert hd(result.items).sources == [source]
    end

    assert call(data, "find_players", %{"limit" => 1}).total == 18_207
  end

  test "Flamengo vs Fluminense returns dated, scored meetings and a consistent head-to-head", %{
    data: data
  } do
    args = %{
      "team" => "Flamengo-RJ",
      "opponent" => "Fluminense",
      "completed_only" => true,
      "limit" => 4
    }

    matches = call(data, "find_matches", args)
    assert matches.total > 4
    assert matches.next_offset == 4

    assert Enum.all?(
             matches.items,
             &(&1.date && &1.competition && is_integer(&1.home_goal) && is_integer(&1.away_goal))
           )

    assert matches.items == Enum.sort_by(matches.items, & &1.date, :desc)

    assert (call(data, "find_matches", Map.put(args, "offset", matches.next_offset)).items --
              matches.items)
           |> length() == 4

    assert %{records: [%{record: first}, %{record: second}]} = call(data, "head_to_head", args)
    assert first.wins == second.losses
    assert first.draws == second.draws
    assert first.goals_for == second.goals_against
    assert first.played == matches.total
  end

  test "latest Flamengo-Corinthians score is available through the same fixture filter", %{
    data: data
  } do
    assert %{items: [match]} =
             call(data, "find_matches", %{
               "team" => "Flamengo",
               "opponent" => "Sport Club Corinthians Paulista",
               "completed_only" => true,
               "limit" => 1
             })

    assert match.date == "2023-10-08"
    assert {match.home_goal, match.away_goal} == {1, 1}
  end

  test "date, side, alias, round and season filters work together", %{data: data} do
    result =
      call(data, "find_matches", %{
        "team" => "SÃO PAULO FC",
        "venue" => "home",
        "competition" => "Brasileirão",
        "season" => 2019,
        "round" => 1,
        "date_from" => "27/04/2019",
        "date_to" => "2019-04-28"
      })

    assert %{total: 1, items: [%{home_key: "sao paulo", season: 2019, round: 1}]} = result
    assert Data.team_key("Flamengo - PI") != Data.team_key("Flamengo - RJ")
    assert Data.team_key("Santos-AP") != Data.team_key("Santos-SP")
  end

  test "Palmeiras 2023 has match statistics and played in multiple competitions", %{data: data} do
    result =
      call(data, "team_record", %{"team" => "Sociedade Esportiva Palmeiras", "season" => 2023})

    assert result.record.played > 30
    assert result.record.played == result.record.wins + result.record.draws + result.record.losses
    assert result.record.goals_for > 0 and result.record.goals_against > 0
    assert Enum.any?(result.by_competition, &(&1.group == "Copa do Brasil"))
    assert Enum.any?(result.by_competition, &(&1.group == "Brasileirão Série A"))
  end

  test "Corinthians' 2022 home record uses recovered scores without double-counting fixtures", %{
    data: data
  } do
    result =
      call(data, "team_record", %{
        "team" => "Corinthians",
        "season" => 2022,
        "competition" => "Série A",
        "venue" => "home"
      })

    assert result.record == result.home
    assert result.away.played == 0
    assert result.record.played == 19
    assert result.record.points == result.record.wins * 3 + result.record.draws
  end

  test "2023 derbies include Fla-Flu and exclude unrelated teams", %{data: data} do
    result =
      call(data, "find_matches", %{"team" => "Flamengo", "season" => 2023, "derby_only" => true})

    assert result.total > 0
    assert Enum.any?(result.items, &("fluminense" in [&1.home_key, &1.away_key]))
    refute Enum.any?(result.items, &("palmeiras" in [&1.home_key, &1.away_key]))
  end

  test "Copa do Brasil finals are selected by stage, including postponed and extended records", %{
    data: data
  } do
    args = %{"competition" => "Copa do Brasil", "stage" => "finals"}
    assert call(data, "find_matches", args).total == 24
    result = call(data, "find_matches", Map.put(args, "season", 2020))
    assert Enum.map(result.items, & &1.date) == ["2021-03-07", "2021-02-28"]
    result = call(data, "competition_results", Map.put(args, "season", 2023))
    assert %{bracket: %{items: [%{stage: "final", aggregate_goals: [1, 2]}]}} = result
  end

  test "the 2018 Libertadores bracket groups knockout legs by tie", %{data: data} do
    result =
      call(data, "competition_results", %{"competition" => "Libertadores", "season" => 2018})

    assert result.total == 126
    assert result.bracket.total == 15
    assert %{stage: "final", legs: [_, _]} = List.last(result.bracket.items)
  end

  test "the calculated 2019 champion and 2020 relegation positions use full league schedules", %{
    data: data
  } do
    result = call(data, "standings", %{"season" => 2019})
    assert result.complete_round_robin

    assert %{team_key: "flamengo", wins: 28, draws: 6, losses: 4, points: 90, champion: true} =
             hd(result.standings)

    result = call(data, "standings", %{"season" => 2020})
    assert result.complete_round_robin
    relegated = for %{relegation_position: true, team_key: key} <- result.standings, do: key
    assert MapSet.new(relegated) == MapSet.new(["vasco", "goias", "coritiba", "botafogo"])
    incomplete = call(data, "standings", %{"season" => 2023})
    refute incomplete.complete_round_robin
    refute Enum.any?(incomplete.standings, & &1.champion)
  end

  test "a Brazilian player lookup retrieves FIFA ratings and attributes", %{data: data} do
    assert %{
             total: 1,
             items: [
               %{
                 name: "Neymar Jr",
                 overall: 92,
                 nationality: "Brazil",
                 skills: %{"Finishing" => finishing}
               }
             ]
           } = call(data, "find_players", %{"name" => "NEYMAR"})

    assert is_integer(finishing)

    assert %{items: [%{name: "Neymar Jr"} | _]} =
             call(data, "find_players", %{"nationality" => "Brazilian", "limit" => 3})

    assert call(data, "find_players", %{"name" => "Gabriel Barbosa"}).total == 0
    assert call(data, "find_players", %{"club" => "Flamengo"}).total == 0
  end

  test "a Grêmio profile joins a normalized roster and match history", %{data: data} do
    args = %{"team" => "Grêmio-RS", "season" => 2019}
    result = call(data, "club_profile", args)
    assert result.results.record.played > 0
    assert result.fifa_roster.total == 20
    forwards = call(data, "find_players", %{"club" => "Gremio", "position" => "forwards"})
    assert forwards.total > 0
    assert Enum.all?(forwards.items, &(&1.position in ~w(LS ST RS LW LF CF RF RW)))

    assert call(data, "find_players", %{"nationality" => "Brazil", "domestic_only" => true}).total >
             0
  end

  test "goal averages, biggest wins, and season trends use scored fixtures", %{data: data} do
    result = call(data, "match_statistics", %{"competition" => "Serie A", "limit" => 3})
    assert result.average_goals > 2.0
    assert result.home_wins + result.away_wins + result.draws == result.played

    assert result.biggest_wins.items |> Enum.map(& &1.margin) |> Enum.sort(:desc) ==
             Enum.map(result.biggest_wins.items, & &1.margin)

    assert Enum.all?(
             Enum.filter(result.by_season, &(&1.group in [2018, 2019])),
             &(&1.statistics.played == 380)
           )

    assert %{available: false} = call(data, "top_scorers")
  end

  test "teams can be ranked for home results, away results, and scoring", %{data: data} do
    for venue <- ["home", "away"] do
      result = call(data, "rank_teams", %{"venue" => venue, "min_matches" => 10, "limit" => 3})
      assert result.total > 3
      assert Enum.all?(result.items, &(&1.played >= 10))

      assert Enum.map(result.items, & &1.win_rate) ==
               Enum.sort(Enum.map(result.items, & &1.win_rate), :desc)
    end

    result =
      call(data, "rank_teams", %{
        "season" => 2023,
        "competition" => "Serie A",
        "metric" => "goals_for"
      })

    assert result.total == 20
    assert hd(result.items).goals_for >= List.last(result.items).goals_for
  end
end
