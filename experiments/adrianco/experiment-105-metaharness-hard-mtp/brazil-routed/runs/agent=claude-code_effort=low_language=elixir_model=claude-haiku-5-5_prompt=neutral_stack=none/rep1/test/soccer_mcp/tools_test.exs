# Context: BDD-style tests for SoccerMcp.Tools — argument validation and the
# formatted answers returned to the LLM.
defmodule SoccerMcp.ToolsTest do
  use ExUnit.Case, async: true
  alias SoccerMcp.{Tools, Fixtures}

  setup do
    %{data: Fixtures.data()}
  end

  test "Given the tool list, Then every tool has a name, description and schema" do
    names = Enum.map(Tools.definitions(), & &1.name)

    assert names == [
             "find_matches",
             "team_record",
             "head_to_head",
             "standings",
             "league_summary",
             "search_players"
           ]

    assert Enum.all?(Tools.definitions(), &(&1.inputSchema.type == "object"))
  end

  describe "find_matches" do
    test "Given a Fla-Flu query with a messy name, Then matches and head-to-head are listed", %{
      data: d
    } do
      assert {:ok, text} =
               Tools.call("find_matches", %{"team" => "Flamengo-RJ", "opponent" => "Fluminense"}, d)

      assert text =~ "Found 2 matches"
      assert text =~ "2023-09-03: Flamengo 2-1 Fluminense (Brasileirao 2023, Round 22)"
      assert text =~ "Head-to-head in dataset: Flamengo 1 wins, 0 draws, 1 losses"
    end

    test "Given a bad date, Then a clear error is returned", %{data: d} do
      assert {:error, msg} = Tools.call("find_matches", %{"from" => "yesterday"}, d)
      assert msg =~ "from must be a date"
    end

    test "Given a bad venue, Then an error is returned", %{data: d} do
      assert {:error, msg} = Tools.call("find_matches", %{"venue" => "neutral"}, d)
      assert msg =~ "venue must be"
    end
  end

  test "team_record formats a record with win rate", %{data: d} do
    assert {:ok, text} = Tools.call("team_record", %{"team" => "Palmeiras", "season" => "2023"}, d)
    assert text =~ "Palmeiras record (2023):"
    assert text =~ "- Matches: 5"
    assert text =~ "Win rate: 20.0%"
  end

  test "team_record requires a team", %{data: d} do
    assert {:error, "Missing required argument: team"} = Tools.call("team_record", %{}, d)
  end

  test "standings returns a numbered table", %{data: d} do
    assert {:ok, text} = Tools.call("standings", %{"season" => 2023}, d)
    assert text =~ "1. Flamengo - 7 pts"
  end

  test "standings with no data is an error", %{data: d} do
    assert {:error, msg} = Tools.call("standings", %{"season" => 1999}, d)
    assert msg =~ "No matches"
  end

  test "league_summary reports goals per match", %{data: d} do
    assert {:ok, text} =
             Tools.call("league_summary", %{"competition" => "brasileirao", "season" => 2019}, d)

    assert text =~ "Average goals per match: 3.5"
  end

  test "search_players by club reports count and average overall", %{data: d} do
    assert {:ok, text} = Tools.call("search_players", %{"club" => "Flamengo"}, d)
    assert text =~ "Players found: 2 (avg overall: 83.0)"
    assert text =~ "1. Arrascaeta"
  end

  test "search_players with no hits says so", %{data: d} do
    assert {:ok, "No players found"} = Tools.call("search_players", %{"name" => "zzz"}, d)
  end

  test "unknown tools and bad argument types are errors, not crashes", %{data: d} do
    assert {:error, "Unknown tool: nope"} = Tools.call("nope", %{}, d)

    assert {:error, "season must be an integer"} =
             Tools.call("find_matches", %{"season" => "abc"}, d)

    assert {:error, _} = Tools.call("find_matches", "not a map", d)
  end
end
