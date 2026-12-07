defmodule SoccerTest do
  use ExUnit.Case, async: true

  alias Soccer.{Data, MCP}

  setup_all do
    {:ok, data: Data.load(Path.expand("../data/kaggle", __DIR__))}
  end

  defp request(data, method, params) do
    message = %{"jsonrpc" => "2.0", "id" => 42, "method" => method, "params" => params}
    MCP.handle_line(data, JSON.encode!(message))
  end

  defp ask(data, name, args \\ %{}) do
    assert %{id: 42, result: %{content: [%{type: "text", text: text}], structuredContent: result}} =
             request(data, "tools/call", %{"name" => name, "arguments" => args})

    assert JSON.decode!(text) == JSON.decode!(JSON.encode!(result))
    result
  end

  test "a client negotiates MCP and discovers typed read-only tools", %{data: data} do
    assert %{result: %{protocolVersion: "2025-11-25", capabilities: %{tools: %{}}}} =
             request(data, "initialize", %{"protocolVersion" => "2025-11-25"})

    assert %{result: %{protocolVersion: "2025-06-18"}} =
             request(data, "initialize", %{"protocolVersion" => "2025-06-18"})

    assert nil ==
             MCP.handle_line(data, ~s({"jsonrpc":"2.0","method":"notifications/initialized"}))

    assert %{result: %{}} = request(data, "ping", %{})
    assert %{result: %{tools: tools}} = request(data, "tools/list", %{})

    assert %{inputSchema: %{required: ["team", "opponent"]}, annotations: %{readOnlyHint: true}} =
             Enum.find(tools, &(&1.name == "head_to_head"))
  end

  test "malformed requests and invalid arguments return protocol errors", %{data: data} do
    assert %{error: %{code: -32700}} = MCP.handle_line(data, "{")
    assert %{error: %{code: -32600}} = MCP.handle_line(data, "[]")
    assert %{error: %{code: -32601}} = request(data, "unknown", %{})

    for {name, args} <- [
          {"unknown", %{}},
          {"team_record", %{}},
          {"matches", %{"date_from" => "2023-02-31"}},
          {"matches", %{"date_from" => "2023-12-31", "date_to" => "2023-01-01"}},
          {"matches", %{"venue" => "away"}},
          {"matches", %{"scored" => 1}},
          {"matches", %{"source" => "fifa_data.csv"}},
          {"players", %{"limit" => 0}},
          {"head_to_head", %{"team" => "Santos-SP", "opponent" => "Santos FC"}}
        ] do
      assert %{error: %{code: -32602}} =
               request(data, "tools/call", %{"name" => name, "arguments" => args})
    end

    assert %{result: %{isError: true}} =
             request(data, "tools/call", %{
               "name" => "standings",
               "arguments" => %{"season" => 2018, "competition" => "Libertadores"}
             })
  end

  test "all six supplied sources load at their advertised counts and are searchable", %{
    data: data
  } do
    counts = %{
      "Brasileirao_Matches.csv" => 4180,
      "Brazilian_Cup_Matches.csv" => 1337,
      "Libertadores_Matches.csv" => 1255,
      "BR-Football-Dataset.csv" => 10296,
      "novo_campeonato_brasileiro.csv" => 6886,
      "fifa_data.csv" => 18207
    }

    assert Map.new(ask(data, "sources").files, &{&1.file, &1.rows}) == counts

    for {source, count} <- Map.delete(counts, "fifa_data.csv") do
      assert %{total: ^count, matches: [%{source: ^source}]} =
               ask(data, "matches", %{"source" => source, "limit" => 1})
    end

    assert %{total: 18207} = ask(data, "players", %{"limit" => 1})
  end

  test "find Flamengo versus Fluminense and paginate without changing the overall record", %{
    data: data
  } do
    args = %{"team" => "Flamengo-RJ", "opponent" => "Fluminense", "limit" => 2}
    first = ask(data, "head_to_head", args)
    second = ask(data, "head_to_head", Map.put(args, "offset", 2))
    assert first.total > 20
    assert first.next_offset == 2
    assert first.record == second.record
    assert first.record.played == first.record.wins + first.record.draws + first.record.losses
    refute Enum.any?(first.matches, &(&1 in second.matches))

    for m <- first.matches ++ second.matches do
      assert Enum.sort([m.home_id, m.away_id]) == ["flamengo", "fluminense"]
      assert {:ok, _} = Date.from_iso8601(m.date)
      assert is_integer(m.home_goal) and is_integer(m.away_goal)
      assert m.competition in ["Brasileirão Série A", "Copa do Brasil"]
    end
  end

  test "the latest scored Flamengo versus Corinthians fixture answers a score follow-up", %{
    data: data
  } do
    assert %{matches: [%{date: "2023-10-08", home_goal: 1, away_goal: 1}]} =
             ask(data, "matches", %{
               "team" => "Flamengo",
               "opponent" => "Corinthians",
               "scored" => true,
               "limit" => 1
             })
  end

  test "Palmeiras 2023 match history includes the correct scored record", %{data: data} do
    args = %{
      "team" => "Sociedade Esportiva Palmeiras",
      "competition" => "Brasileirão",
      "season" => 2023
    }

    assert %{total: 37} = ask(data, "matches", args)

    assert %{
             record: %{
               played: 37,
               wins: 19,
               draws: 10,
               losses: 8,
               goals_for: 61,
               goals_against: 32
             }
           } =
             ask(data, "team_record", args)
  end

  test "home and away queries recognize the full Corinthians club name", %{data: data} do
    args = %{
      "team" => "Sport Club Corinthians Paulista",
      "competition" => "Serie A",
      "season" => 2022
    }

    assert %{
             record: %{
               played: 19,
               wins: 12,
               draws: 4,
               losses: 3,
               goals_for: 24,
               goals_against: 11,
               win_rate: 63.16
             },
             away: %{played: 0}
           } =
             ask(data, "team_record", Map.put(args, "venue", "home"))

    assert %{record: %{played: 19}, home: %{played: 0}} =
             ask(data, "team_record", Map.put(args, "venue", "away"))
  end

  test "historical dates are normalized and used in inclusive date bounds", %{data: data} do
    assert %{
             matches: [%{date: "2003-03-29", venue: "Brinco de Ouro", home_goal: 4, away_goal: 2}],
             total: 1
           } =
             ask(data, "matches", %{
               "team" => "Guarani-SP",
               "date_from" => "29/03/2003",
               "date_to" => "2003-03-29",
               "competition" => "Serie A"
             })
  end

  test "Copa do Brasil final legs are searchable and preserve extended statistics", %{data: data} do
    assert %{total: 24} =
             ask(data, "matches", %{"competition" => "Copa do Brasil", "stage" => "final"})

    assert %{matches: [leg1, leg2], total: 2} =
             ask(data, "matches", %{
               "competition" => "Copa do Brasil",
               "stage" => "final",
               "season" => 2023
             })

    assert %{
             date: "2023-09-24",
             home_goal: 1,
             away_goal: 1,
             statistics: %{"total_corners" => 6}
           } = leg1

    assert %{date: "2023-09-17", home_goal: 0, away_goal: 1} = leg2
  end

  test "delayed cup final legs belong to the 2020 season", %{data: data} do
    assert %{total: 2, matches: rows} =
             ask(data, "matches", %{
               "competition" => "Copa do Brasil",
               "stage" => "final",
               "season" => 2020
             })

    assert Enum.all?(rows, &String.starts_with?(&1.date, "2021-"))
  end

  test "unscored fixtures remain visible and are excluded from averages", %{data: data} do
    args = %{"source" => "Libertadores_Matches.csv", "scored" => false}
    assert %{total: total, matches: rows} = ask(data, "matches", args)
    assert total > 0
    assert Enum.any?(rows, &is_nil(&1.home_goal))

    assert %{fixtures: ^total, played: 0, goals: 0, goals_per_match: nil} =
             ask(data, "statistics", args)
  end

  test "2023 derbies use rivalry pairs and keep distinct namesakes apart", %{data: data} do
    assert Data.team("Botafogo-SP") != Data.team("Botafogo-RJ")
    assert Data.team("Flamengo-PI") != Data.team("Flamengo-RJ")
    assert Data.team("América-MG") != Data.team("América-RN")

    assert %{total: count, matches: [match]} =
             ask(data, "matches", %{"season" => 2023, "derbies" => true, "limit" => 1})

    assert count > 10
    assert Enum.sort([match.home_id, match.away_id]) == ["santos", "sao paulo"]
  end

  test "Palmeiras competition history and comparison with Santos span datasets", %{data: data} do
    assert %{competitions: competitions} = ask(data, "team_record", %{"team" => "Palmeiras"})

    assert Enum.map(competitions, & &1.group) ==
             ["Brasileirão Série A", "Copa Libertadores", "Copa do Brasil"]

    assert %{record: %{wins: wins, losses: losses}} =
             ask(data, "head_to_head", %{
               "team" => "Palmeiras",
               "opponent" => "Santos",
               "limit" => 1
             })

    assert wins > 0 and losses > 0
  end

  test "the FIFA snapshot returns the highest-rated Brazilian players with skills", %{data: data} do
    assert %{total: total, players: [player | remaining]} =
             ask(data, "players", %{"nationality" => "Brazilian", "limit" => 5})

    assert total > 5

    assert %{
             name: "Neymar Jr",
             overall: 92,
             position: "LW",
             nationality: "Brazil",
             attributes: %{"Dribbling" => _}
           } = player

    assert Enum.all?(remaining, &(&1.overall <= player.overall and &1.nationality == "Brazil"))
  end

  test "name filters ignore accents and preserve snapshot gaps", %{data: data} do
    assert %{players: [%{name: "Neymar Jr"}]} = ask(data, "players", %{"name" => "NÉYMAR"})
    assert %{total: 0} = ask(data, "players", %{"name" => "Gabriel Barbosa"})
    assert %{total: 0} = ask(data, "players", %{"club" => "Flamengo"})

    assert %{total: 0} =
             ask(data, "players", %{"club" => "São Paulo FC", "position" => "forward"})
  end

  test "FIFA club filters and the club profile join roster with match history", %{data: data} do
    assert %{total: count, players: players} =
             ask(data, "players", %{"club" => "Santos FC", "position" => "forward"})

    assert count > 0

    assert Enum.all?(
             players,
             &(&1.club == "Santos" and &1.position in ~w(LS ST RS LW LF CF RF RW))
           )

    assert %{
             total: 20,
             average_overall: 70.2,
             competitions: competitions,
             players: [%{club: "Santos"}]
           } =
             ask(data, "club_profile", %{"team" => "Santos-SP", "limit" => 1})

    assert Enum.any?(competitions, &(&1.group == "Copa Libertadores" and &1.record.played > 0))

    assert %{clubs: club_groups} =
             ask(data, "players", %{
               "nationality" => "Brazil",
               "brazilian_clubs" => true,
               "group_by_club" => true,
               "limit" => 1
             })

    assert Enum.any?(club_groups, &(&1.club == "Santos" and &1.players > 0))
    refute Enum.any?(club_groups, &(&1.club == "Paris Saint-Germain"))
  end

  test "2019 standings count a fixture appearing in three files once", %{data: data} do
    assert %{
             champion: "Flamengo",
             complete_double_round_robin: true,
             standings: [
               %{team: "Flamengo", points: 90, played: 38, wins: 28, draws: 6, losses: 4},
               %{team: "Santos", points: 74},
               %{team: "Palmeiras", points: 74} | _
             ]
           } = ask(data, "standings", %{"season" => 2019})

    assert %{total: 380, matches: matches} =
             ask(data, "matches", %{"season" => 2019, "competition" => "Serie A", "limit" => 10})

    assert Enum.any?(matches, &(length(&1.sources) == 3))
  end

  test "duplicate observations and stray extended rows do not pollute complete league seasons", %{
    data: data
  } do
    for season <- 2012..2022 do
      assert %{complete_double_round_robin: true, standings: standings} =
               ask(data, "standings", %{"season" => season})

      assert length(standings) == 20
      assert Enum.all?(standings, &(&1.played == 38))
    end
  end

  test "2020 relegation places and incomplete 2023 coverage are explicit", %{data: data} do
    assert %{relegation_places: relegated} = ask(data, "standings", %{"season" => 2020})
    assert Enum.map(relegated, & &1.team_id) == ~w(vasco goias coritiba botafogo)

    assert %{champion: nil, complete_double_round_robin: false, relegation_places: []} =
             ask(data, "standings", %{"season" => 2023})
  end

  test "2018 Libertadores bracket groups knockout legs and omits group play", %{data: data} do
    result = ask(data, "bracket", %{"season" => 2018})

    assert Enum.map(result.stages, &{&1.stage, length(&1.ties)}) ==
             [{"round of 16", 8}, {"quarterfinals", 4}, {"semifinals", 2}, {"final", 1}]

    assert %{ties: [%{teams: ["boca juniors", "river plate"], legs: [_, _]}]} =
             List.last(result.stages)
  end

  test "compare 2018 and 2019 goals and aggregate home and away results", %{data: data} do
    assert %{
             played: 760,
             seasons: [%{season: 2018, played: 380}, %{season: 2019, played: 380}],
             goals_per_match: average,
             home_win_rate: home,
             away_win_rate: away,
             draw_rate: draw,
             biggest_wins: [_, _]
           } =
             ask(data, "statistics", %{
               "competition" => "Serie A",
               "seasons" => [2018, 2019],
               "limit" => 2
             })

    assert average > 2 and average < 3
    assert_in_delta home + away + draw, 100, 0.02
  end

  test "rank 2023 goals and compare best home and away teams", %{data: data} do
    assert %{teams: [%{team_id: "gremio", goals_for: 63}]} =
             ask(data, "rank_teams", %{
               "season" => 2023,
               "competition" => "Serie A",
               "metric" => "goals_for",
               "limit" => 1
             })

    for venue <- ["home", "away"] do
      assert %{teams: [first, second]} =
               ask(data, "rank_teams", %{
                 "season" => 2022,
                 "competition" => "Serie A",
                 "venue" => venue,
                 "minimum_played" => 19,
                 "limit" => 2
               })

      assert first.played == 19
      assert first.win_rate >= second.win_rate
    end
  end

  test "raw goals permit biggest-win searches while individual scorers are unavailable", %{
    data: data
  } do
    assert %{available: false} = ask(data, "top_scorers", %{"season" => 2023})
    assert %{biggest_wins: [one, two]} = ask(data, "statistics", %{"limit" => 2})
    assert abs(one.home_goal - one.away_goal) >= abs(two.home_goal - two.away_goal)
    assert abs(one.home_goal - one.away_goal) >= 7
  end

  @tag :tmp_dir
  test "the stdio process exchanges UTF-8 JSON and ignores notifications", %{tmp_dir: tmp_dir} do
    input = Path.join(tmp_dir, "requests.jsonl")

    requests = [
      %{jsonrpc: "2.0", id: 1, method: "initialize", params: %{protocolVersion: "2025-11-25"}},
      %{jsonrpc: "2.0", method: "notifications/initialized"},
      %{
        jsonrpc: "2.0",
        id: 2,
        method: "tools/call",
        params: %{
          name: "matches",
          arguments: %{team: "São Paulo", season: 2019, competition: "Brasileirão", limit: 1}
        }
      }
    ]

    File.write!(input, Enum.map(requests, &[JSON.encode!(&1), "\n"]))

    assert {output, 0} =
             System.cmd("sh", [
               "-c",
               ~S|exec "$1" -pa "$2" -e 'Soccer.MCP.main(System.argv())' -- "$3" < "$4"|,
               "soccer-test",
               System.find_executable("elixir"),
               Application.app_dir(:soccer, "ebin"),
               Path.expand("../data/kaggle", __DIR__),
               input
             ])

    assert [initialize, result] =
             output |> String.split("\n", trim: true) |> Enum.map(&JSON.decode!/1)

    assert %{"id" => 1, "result" => %{"protocolVersion" => "2025-11-25"}} = initialize

    assert %{
             "id" => 2,
             "result" => %{
               "structuredContent" => %{
                 "matches" => [
                   %{"competition" => "Brasileirão Série A"}
                 ]
               }
             }
           } = result
  end

  test "loaded lookups and aggregates meet response targets including MCP serialization", %{
    data: data
  } do
    {lookup, _} = :timer.tc(fn -> ask(data, "players", %{"name" => "Neymar"}) end)
    {aggregate, _} = :timer.tc(fn -> ask(data, "statistics") end)
    assert lookup < 2_000_000
    assert aggregate < 5_000_000
  end
end
