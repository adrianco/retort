# Context: BDD-style tests for SoccerMcp.Loader, including an integration test
# over the real Kaggle files in data/kaggle.
defmodule SoccerMcp.LoaderTest do
  use ExUnit.Case, async: true
  alias SoccerMcp.Loader

  describe "parse_date/1" do
    test "Given ISO dates with or without time, Then they parse" do
      assert Loader.parse_date("2023-09-24") == ~D[2023-09-24]
      assert Loader.parse_date("2012-05-19 18:30:00") == ~D[2012-05-19]
    end

    test "Given Brazilian DD/MM/YYYY dates, Then they parse" do
      assert Loader.parse_date("29/03/2003") == ~D[2003-03-29]
    end

    test "Given garbage, Then nil" do
      assert Loader.parse_date("not a date") == nil
    end
  end

  describe "parse_matches/2" do
    test "Given a Brasileirão row with state suffixes, Then teams are normalized" do
      csv = """
      "datetime","home_team","home_team_state","away_team","away_team_state","home_goal","away_goal","season","round"
      2012-05-19 18:30:00,"Palmeiras-SP","SP","Portuguesa-SP","SP",1,1,2012,1
      """

      assert [m] = Loader.parse_matches(:brasileirao, csv)
      assert m.home == "palmeiras"
      assert m.away == "portuguesa"
      assert {m.home_goals, m.away_goals} == {1, 1}
      assert m.competition == "Brasileirao"
      assert m.round == "1"
    end

    test "Given a Libertadores row with string goals, Then goals are integers" do
      csv = """
      "datetime","home_team","away_team","home_goal","away_goal","season","stage"
      2013-02-12 20:15:00,"Nacional (URU)","Barcelona-EQU","2","2",2013,"group stage"
      """

      assert [m] = Loader.parse_matches(:libertadores, csv)
      assert {m.home_goals, m.away_goals} == {2, 2}
      assert m.stage == "group stage"
      assert m.home == "nacional"
    end

    test "Given rows with missing goals, Then they are dropped" do
      csv = """
      "datetime","home_team","away_team","home_goal","away_goal","season","round"
      2020-01-01,"A","B",,,2020,1
      """

      assert Loader.parse_matches(:cup, csv) == []
    end
  end

  describe "dedupe/1" do
    test "Given the same match in two sources a day apart, Then it is kept once" do
      a = %{
        competition: "Brasileirao",
        date: ~D[2019-10-27],
        home: "flamengo",
        away: "gremio",
        home_goals: 5,
        away_goals: 0
      }

      b = %{a | date: ~D[2019-10-28]}
      assert [^a] = Loader.dedupe([a, b])
    end

    test "Given a return fixture between the same teams weeks later, Then both are kept" do
      a = %{
        competition: "Brasileirao",
        date: ~D[2019-10-27],
        home: "flamengo",
        away: "gremio",
        home_goals: 5,
        away_goals: 0
      }

      b = %{a | home: "gremio", away: "flamengo", date: ~D[2020-03-01]}
      assert length(Loader.dedupe([a, b])) == 2
    end
  end

  describe "load_dir/1 (real Kaggle data)" do
    test "Given data/kaggle, When loaded, Then all match files and players are queryable" do
      assert {:ok, %{matches: matches, players: players}} = Loader.load_dir("data/kaggle")
      competitions = matches |> Enum.map(& &1.competition) |> Enum.uniq()
      assert "Brasileirao" in competitions
      assert "Copa do Brasil" in competitions
      assert "Libertadores" in competitions
      assert length(matches) > 10_000
      assert length(players) > 18_000
    end

    test "Given a missing directory, Then an error is returned" do
      assert {:error, {"Brasileirao_Matches.csv", :enoent}} = Loader.load_dir("no/such/dir")
    end
  end
end
